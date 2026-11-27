//! Noise channel (channel 4) with a 15-bit LFSR.
//!
//! LFSR clock shifts of 14 and 15 do not clock the register (hardware quirk).

use ninrust_core::{CoreResult, StateReader, StateWriter};

use super::envelope::{Envelope, dac_enabled};
use super::length::Length;

/// Noise channel.
#[derive(Debug, Clone)]
pub(super) struct Noise {
    /// Channel status flag (NR52 bit).
    pub enabled: bool,
    dac: bool,
    /// Length counter.
    pub length: Length,
    /// Volume envelope.
    pub envelope: Envelope,
    shift: u8,
    width7: bool,
    divisor_code: u8,
    /// LFSR state (15 bits).
    pub lfsr: u16,
    timer: i32,
}

impl Noise {
    /// Creates a silent channel.
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac: false,
            length: Length::new(64),
            envelope: Envelope::default(),
            shift: 0,
            width7: false,
            divisor_code: 0,
            lfsr: 0x7FFF,
            timer: 0,
        }
    }

    /// Power-off reset: everything clears except the length counter (DMG).
    pub fn power_off(&mut self) {
        let counter = self.length.counter;
        *self = Self::new();
        self.length.counter = counter;
    }

    /// NR41 write: length load (also allowed while powered off).
    pub fn write_length(&mut self, v: u8) {
        self.length.load_value(v & 0x3F);
    }

    /// NR42 write: envelope and DAC power.
    pub fn write_nr42(&mut self, v: u8) {
        self.envelope.write(v);
        self.dac = dac_enabled(v);
        if !self.dac {
            self.enabled = false;
        }
    }

    /// NR43 write: clock shift, width and divisor.
    pub fn write_nr43(&mut self, v: u8) {
        self.shift = v >> 4;
        self.width7 = v & 0x08 != 0;
        self.divisor_code = v & 7;
    }

    /// NR44 write: length enable and trigger.
    pub fn write_nr44(&mut self, v: u8) {
        self.length.enabled = v & 0x40 != 0;
        if v & 0x80 != 0 {
            self.enabled = self.dac;
            self.length.trigger();
            self.envelope.trigger();
            self.lfsr = 0x7FFF;
            self.timer = self.period();
        }
    }

    fn period(&self) -> i32 {
        let divisor: i32 = match self.divisor_code {
            0 => 8,
            1 => 16,
            2 => 32,
            3 => 48,
            4 => 64,
            5 => 80,
            6 => 96,
            _ => 112,
        };
        divisor << self.shift.min(15)
    }

    /// Advances the LFSR one step.
    pub fn step_lfsr(&mut self) {
        let bit = (self.lfsr ^ (self.lfsr >> 1)) & 1;
        self.lfsr = (self.lfsr >> 1) | (bit << 14);
        if self.width7 {
            self.lfsr = (self.lfsr & !(1 << 6)) | (bit << 6);
        }
    }

    /// Advances the frequency timer by `t_cycles`.
    pub fn clock(&mut self, t_cycles: i32) {
        self.timer -= t_cycles;
        while self.timer <= 0 {
            self.timer += self.period();
            if self.shift < 14 {
                self.step_lfsr();
            }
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

    /// Digital output 0..=15.
    pub fn output(&self) -> u8 {
        if self.enabled && self.lfsr & 1 == 0 {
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
        self.length.save(w);
        self.envelope.save(w);
        w.write_u8(self.shift);
        w.write_bool(self.width7);
        w.write_u8(self.divisor_code);
        w.write_u16(self.lfsr);
        w.write_i32(self.timer);
    }

    /// Restores the channel.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        self.dac = r.read_bool()?;
        self.length.load(r)?;
        self.envelope.load(r)?;
        self.shift = r.read_u8()? & 15;
        self.width7 = r.read_bool()?;
        self.divisor_code = r.read_u8()? & 7;
        self.lfsr = r.read_u16()? & 0x7FFF;
        self.timer = r.read_i32()?.clamp(-8192, 4_000_000);
        Ok(())
    }
}
