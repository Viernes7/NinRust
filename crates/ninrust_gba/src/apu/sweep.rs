//! Frequency sweep unit of channel 1.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Sweep unit (clocked at 128 Hz by the frame sequencer).
#[derive(Default)]
pub(super) struct Sweep {
    period: u8,
    negate: bool,
    shift: u8,
    timer: u8,
    enabled: bool,
    shadow: u16,
}

impl Sweep {
    /// Writes SOUND1CNT_L (low byte).
    pub(super) fn write(&mut self, v: u8) {
        self.period = (v >> 4) & 7;
        self.negate = v & 8 != 0;
        self.shift = v & 7;
    }

    fn calc(&self) -> u16 {
        let delta = self.shadow >> self.shift;
        if self.negate {
            self.shadow.wrapping_sub(delta)
        } else {
            self.shadow.wrapping_add(delta)
        }
    }

    fn reload(&mut self) {
        self.timer = if self.period == 0 { 8 } else { self.period };
    }

    /// Trigger: returns true if the first calculation overflows (disables the channel).
    pub(super) fn trigger(&mut self, freq: u16) -> bool {
        self.shadow = freq;
        self.reload();
        self.enabled = self.period != 0 || self.shift != 0;
        self.shift != 0 && self.calc() > 2047
    }

    /// One 128 Hz clock; may update `freq`. Returns true if the channel must be disabled.
    pub(super) fn clock(&mut self, freq: &mut u16) -> bool {
        self.timer = self.timer.saturating_sub(1);
        if self.timer != 0 {
            return false;
        }
        self.reload();
        if !self.enabled || self.period == 0 {
            return false;
        }
        let new = self.calc();
        if new > 2047 {
            return true;
        }
        if self.shift != 0 {
            self.shadow = new;
            *freq = new;
            return self.calc() > 2047;
        }
        false
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&[self.period, u8::from(self.negate), self.shift, self.timer]);
        w.write_bool(self.enabled);
        w.write_u16(self.shadow);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let b = r.read_bytes(4)?;
        self.period = b[0] & 7;
        self.negate = b[1] != 0;
        self.shift = b[2] & 7;
        self.timer = b[3] & 15;
        self.enabled = r.read_bool()?;
        self.shadow = r.read_u16()? & 0x7FF;
        Ok(())
    }
}
