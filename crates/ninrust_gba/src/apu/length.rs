//! Length counter shared by the four legacy channels.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Length counter (clocked at 256 Hz by the frame sequencer).
#[derive(Default)]
pub(super) struct Length {
    counter: u16,
    pub(super) enabled: bool,
}

impl Length {
    /// Loads the counter with `max - value` (64 for square/noise, 256 for wave).
    pub(super) fn load(&mut self, value: u16, max: u16) {
        self.counter = max - value.min(max);
    }

    /// Reloads an expired counter on trigger.
    pub(super) fn trigger(&mut self, max: u16) {
        if self.counter == 0 {
            self.counter = max;
        }
    }

    /// Clocks the counter; returns true when the channel must be disabled.
    pub(super) fn clock(&mut self) -> bool {
        if self.enabled && self.counter > 0 {
            self.counter -= 1;
            return self.counter == 0;
        }
        false
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_u16(self.counter);
        w.write_bool(self.enabled);
    }

    pub(super) fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.counter = r.read_u16()?.min(256);
        self.enabled = r.read_bool()?;
        Ok(())
    }
}
