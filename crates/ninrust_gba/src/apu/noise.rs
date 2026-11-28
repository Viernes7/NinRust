//! Channel 4: LFSR noise.

use super::envelope::Envelope;
use super::length::Length;
use super::timer;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Read-back masks (length, envelope, clock/width/divider, control).
const READ_MASK: [u8; 4] = [0, 0xFF, 0xFF, 0x40];

/// Noise channel.
pub(super) struct Noise {
    regs: [u8; 4],
    env: Envelope,
    length: Length,
    pub(super) lfsr: u16,
    active: bool,
    timer: u32,
}

impl Noise {
    pub(super) fn new() -> Self {
        Self {
            regs: [0; 4],
            env: Envelope::default(),
            length: Length::default(),
            lfsr: 0x7FFF,
            active: false,
            timer: 32,
        }
    }

    pub(super) fn reset(&mut self) {
        *self = Self::new();
    }

    pub(super) fn active(&self) -> bool {
        self.active
    }

    /// LFSR step period in 16.78 MHz cycles: GB divider table scaled by 4.
    fn period(&self) -> u32 {
        let div = u32::from(self.regs[2] & 7);
        let base = if div == 0 { 8 } else { div * 16 };
        (base << (self.regs[2] >> 4)) * 4
    }

    /// Reads register byte `rel` (0..=3).
    pub(super) fn read(&self, rel: usize) -> u8 {
        self.regs[rel] & READ_MASK[rel]
    }

    /// Writes register byte `rel` (0 = length, 1 = envelope, 2 = clock, 3 = control).
    pub(super) fn write(&mut self, rel: usize, v: u8) {
        self.regs[rel] = v;
        match rel {
            0 => self.length.load(u16::from(v & 0x3F), 64),
            1 => {
                self.env.write(v);
                if !self.env.dac_on() {
                    self.active = false;
                }
            }
            3 => {
                self.length.enabled = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.active = self.env.dac_on();
                    self.length.trigger(64);
                    self.timer = self.period();
                    self.env.trigger();
                    self.lfsr = 0x7FFF;
                }
            }
            _ => {}
        }
    }

    /// One LFSR shift (7-bit mode when SOUND4CNT_H bit 3 is set).
    pub(super) fn clock_lfsr(&mut self) {
        let x = (self.lfsr ^ (self.lfsr >> 1)) & 1;
        self.lfsr = (self.lfsr >> 1) | (x << 14);
        if self.regs[2] & 8 != 0 {
            self.lfsr = (self.lfsr & !0x40) | (x << 6);
        }
    }

    /// Advances the LFSR timer by `cycles` CPU cycles.
    pub(super) fn advance(&mut self, cycles: u32) {
        if self.active {
            let period = self.period();
            for _ in 0..timer::advance(&mut self.timer, period, cycles) {
                self.clock_lfsr();
            }
        }
    }

    pub(super) fn clock_length(&mut self) {
        if self.length.clock() {
            self.active = false;
        }
    }

    pub(super) fn clock_envelope(&mut self) {
        self.env.clock();
    }

    /// Current output 0..=15.
    pub(super) fn output(&self) -> u8 {
        if self.active && self.lfsr & 1 == 0 {
            self.env.volume()
        } else {
            0
        }
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&self.regs);
        self.env.save(w);
        self.length.save(w);
        w.write_u16(self.lfsr);
        w.write_bool(self.active);
        w.write_u32(self.timer);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.regs)?;
        self.env.load(r)?;
        self.length.load_state(r)?;
        self.lfsr = r.read_u16()? & 0x7FFF;
        self.active = r.read_bool()?;
        self.timer = r.read_u32()?.clamp(1, (112 * 4) << 15);
        Ok(())
    }
}
