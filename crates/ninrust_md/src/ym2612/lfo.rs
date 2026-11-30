//! Low-frequency oscillator for vibrato (PM) and tremolo (AM).

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::tables::LFO_PERIOD;

/// LFO state.
#[derive(Clone, Debug, Default)]
pub struct Lfo {
    pub(super) enabled: bool,
    pub(super) freq: u8,
    timer: u16,
    cnt: u8,
}

impl Lfo {
    /// Applies a write to register `$22`.
    pub fn write(&mut self, value: u8) {
        self.enabled = value & 8 != 0;
        self.freq = value & 7;
        if !self.enabled {
            self.cnt = 0;
            self.timer = 0;
        }
    }

    /// Advances one sample.
    pub fn tick(&mut self) {
        if !self.enabled {
            return;
        }
        self.timer += 1;
        if self.timer >= LFO_PERIOD[usize::from(self.freq)] {
            self.timer = 0;
            self.cnt = (self.cnt + 1) & 127;
        }
    }

    /// Triangle tremolo amplitude, 0..=126.
    pub fn am(&self) -> u32 {
        let c = u32::from(self.cnt);
        if c < 64 { c * 2 } else { (127 - c) * 2 }
    }

    /// Signed vibrato step, -7..=7.
    pub fn pm(&self) -> i32 {
        let tri = i32::from(self.cnt & 63);
        let t = if tri < 32 { tri } else { 63 - tri };
        let v = t >> 2;
        if self.cnt & 64 != 0 { -v } else { v }
    }

    pub(super) fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.enabled);
        w.write_u8(self.freq);
        w.write_u16(self.timer);
        w.write_u8(self.cnt);
    }

    pub(super) fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        self.freq = r.read_u8()? & 7;
        self.timer = r.read_u16()?;
        self.cnt = r.read_u8()? & 127;
        Ok(())
    }
}
