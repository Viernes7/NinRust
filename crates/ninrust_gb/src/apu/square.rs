//! Square channels: channel 1 (with frequency sweep) and channel 2.

use ninrust_core::{CoreResult, StateReader, StateWriter};

use super::envelope::{Envelope, dac_enabled};
use super::length::Length;

/// Frequency sweep unit (channel 1 only).
///
/// Quirk implemented: clearing the negate bit after a negate calculation
/// disables the channel. Not implemented: the extra length clock when
/// enabling length on a length-clocking step.
#[derive(Debug, Clone, Default)]
struct Sweep {
    period: u8,
    negate: bool,
    shift: u8,
    timer: u8,
    shadow: u16,
    active: bool,
    negate_used: bool,
}

/// Square wave channel.
#[derive(Debug, Clone)]
pub(super) struct Square {
    has_sweep: bool,
    /// Channel status flag (NR52 bit).
    pub enabled: bool,
    dac: bool,
    duty: u8,
    /// Length counter.
    pub length: Length,
    /// Volume envelope.
    pub envelope: Envelope,
    /// 11-bit frequency value.
    pub freq: u16,
    timer: i32,
    pos: u8,
    sweep: Sweep,
}

impl Square {
    /// Creates a channel; `has_sweep` is true for channel 1.
    pub fn new(has_sweep: bool) -> Self {
        Self {
            has_sweep,
            enabled: false,
            dac: false,
            duty: 0,
            length: Length::new(64),
            envelope: Envelope::default(),
            freq: 0,
            timer: 0,
            pos: 0,
            sweep: Sweep::default(),
        }
    }

    /// Power-off reset: everything clears except the length counter (DMG).
    pub fn power_off(&mut self) {
        let counter = self.length.counter;
        *self = Self::new(self.has_sweep);
        self.length.counter = counter;
    }

    /// NRx0 write (sweep register, channel 1).
    pub fn write_nrx0(&mut self, v: u8) {
        let negate = v & 0x08 != 0;
        if self.sweep.negate_used && self.sweep.negate && !negate {
            self.enabled = false;
        }
        self.sweep.period = (v >> 4) & 7;
        self.sweep.negate = negate;
        self.sweep.shift = v & 7;
    }

    /// NRx1 write: duty and length load.
    pub fn write_nrx1(&mut self, v: u8) {
        self.duty = v >> 6;
        self.write_length(v);
    }

    /// Length-only part of an NRx1 write (also allowed while powered off).
    pub fn write_length(&mut self, v: u8) {
        self.length.load_value(v & 0x3F);
    }

    /// NRx2 write: envelope and DAC power.
    pub fn write_nrx2(&mut self, v: u8) {
        self.envelope.write(v);
        self.dac = dac_enabled(v);
        if !self.dac {
            self.enabled = false;
        }
    }

    /// NRx3 write: frequency low byte.
    pub fn write_nrx3(&mut self, v: u8) {
        self.freq = (self.freq & 0x700) | u16::from(v);
    }

    /// NRx4 write: frequency high bits, length enable and trigger.
    pub fn write_nrx4(&mut self, v: u8) {
        self.freq = (self.freq & 0xFF) | (u16::from(v & 7) << 8);
        self.length.enabled = v & 0x40 != 0;
        if v & 0x80 != 0 {
            self.trigger();
        }
    }

    fn period(&self) -> i32 {
        (2048 - i32::from(self.freq & 0x7FF)) * 4
    }

    fn trigger(&mut self) {
        self.enabled = self.dac;
        self.length.trigger();
        self.timer = self.period();
        self.envelope.trigger();
        if self.has_sweep {
            self.sweep.shadow = self.freq;
            self.sweep.timer = sweep_period(self.sweep.period);
            self.sweep.active = self.sweep.period != 0 || self.sweep.shift != 0;
            self.sweep.negate_used = false;
            if self.sweep.shift != 0 {
                self.sweep_calc();
            }
        }
    }

    /// Computes the next sweep frequency; overflow disables the channel.
    fn sweep_calc(&mut self) -> u16 {
        let delta = self.sweep.shadow >> self.sweep.shift;
        let new = if self.sweep.negate {
            self.sweep.negate_used = true;
            self.sweep.shadow.wrapping_sub(delta)
        } else {
            self.sweep.shadow.wrapping_add(delta)
        };
        if new > 2047 {
            self.enabled = false;
        }
        new
    }

    /// Advances the frequency timer by `t_cycles`.
    pub fn clock(&mut self, t_cycles: i32) {
        self.timer -= t_cycles;
        while self.timer <= 0 {
            self.timer += self.period();
            self.pos = (self.pos + 1) & 7;
        }
    }

    /// Length clock (frame sequencer).
    pub fn clock_length(&mut self) {
        if self.length.clock() {
            self.enabled = false;
        }
    }

    /// Envelope clock (frame sequencer step 7).
    pub fn clock_envelope(&mut self) {
        self.envelope.clock();
    }

    /// Sweep clock (frame sequencer steps 2 and 6).
    pub fn clock_sweep(&mut self) {
        if !self.has_sweep {
            return;
        }
        self.sweep.timer = self.sweep.timer.saturating_sub(1);
        if self.sweep.timer == 0 {
            self.sweep.timer = sweep_period(self.sweep.period);
            if self.sweep.active && self.sweep.period != 0 {
                let new = self.sweep_calc();
                if new <= 2047 && self.sweep.shift != 0 {
                    self.sweep.shadow = new;
                    self.freq = new;
                    self.sweep_calc();
                }
            }
        }
    }

    /// Digital output 0..=15.
    pub fn output(&self) -> u8 {
        let pattern: u8 = match self.duty & 3 {
            0 => 0x01,
            1 => 0x81,
            2 => 0x87,
            _ => 0x7E,
        };
        if self.enabled && (pattern >> self.pos) & 1 != 0 {
            self.envelope.volume
        } else {
            0
        }
    }

    /// Centered DAC output (-15..=15); 0 when the DAC is off.
    pub fn analog(&self) -> i32 {
        if self.dac {
            i32::from(self.output()) * 2 - 15
        } else {
            0
        }
    }

    /// Serializes the channel.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_bool(self.enabled);
        w.write_bool(self.dac);
        w.write_u8(self.duty);
        self.length.save(w);
        self.envelope.save(w);
        w.write_u16(self.freq);
        w.write_i32(self.timer);
        w.write_u8(self.pos);
        let s = &self.sweep;
        w.write_u8(s.period);
        w.write_bool(s.negate);
        w.write_u8(s.shift);
        w.write_u8(s.timer);
        w.write_u16(s.shadow);
        w.write_bool(s.active);
        w.write_bool(s.negate_used);
    }

    /// Restores the channel.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        self.dac = r.read_bool()?;
        self.duty = r.read_u8()? & 3;
        self.length.load(r)?;
        self.envelope.load(r)?;
        self.freq = r.read_u16()? & 0x7FF;
        self.timer = r.read_i32()?.clamp(-8192, 8192);
        self.pos = r.read_u8()? & 7;
        self.sweep.period = r.read_u8()? & 7;
        self.sweep.negate = r.read_bool()?;
        self.sweep.shift = r.read_u8()? & 7;
        self.sweep.timer = r.read_u8()? & 15;
        self.sweep.shadow = r.read_u16()? & 0x7FF;
        self.sweep.active = r.read_bool()?;
        self.sweep.negate_used = r.read_bool()?;
        Ok(())
    }
}

/// Sweep period with 0 treated as 8.
fn sweep_period(period: u8) -> u8 {
    if period == 0 { 8 } else { period }
}
