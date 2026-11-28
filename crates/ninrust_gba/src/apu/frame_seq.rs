//! 512 Hz frame sequencer.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// CPU cycles per frame-sequencer tick (16_777_216 / 512).
pub(super) const TICK_CYCLES: u32 = 32_768;

/// Frame sequencer: length at steps 0/2/4/6, sweep at 2/6, envelope at 7.
pub(super) struct FrameSeq {
    remaining: u32,
    step: u8,
}

impl FrameSeq {
    pub(super) fn new() -> Self {
        Self {
            remaining: TICK_CYCLES,
            step: 0,
        }
    }

    /// Cycles until the next tick.
    pub(super) fn remaining(&self) -> u32 {
        self.remaining
    }

    /// Advances by `cycles` (never beyond the next tick); returns the step that fired.
    pub(super) fn advance(&mut self, cycles: u32) -> Option<u8> {
        self.remaining = self.remaining.saturating_sub(cycles);
        if self.remaining == 0 {
            self.remaining = TICK_CYCLES;
            let s = self.step;
            self.step = (self.step + 1) & 7;
            Some(s)
        } else {
            None
        }
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_u32(self.remaining);
        w.write_u8(self.step);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.remaining = r.read_u32()?.clamp(1, TICK_CYCLES);
        self.step = r.read_u8()? & 7;
        Ok(())
    }
}
