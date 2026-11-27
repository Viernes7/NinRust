//! Length counter shared by all four channels.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Length counter (64 steps, or 256 for the wave channel).
#[derive(Debug, Clone)]
pub(super) struct Length {
    /// Remaining steps.
    pub counter: u16,
    /// Whether the counter can disable the channel (NRx4 bit 6).
    pub enabled: bool,
    max: u16,
}

impl Length {
    /// Creates a counter whose full length is `max`.
    pub fn new(max: u16) -> Self {
        Self {
            counter: 0,
            enabled: false,
            max,
        }
    }

    /// Loads the counter from an NRx1 length value.
    pub fn load_value(&mut self, value: u8) {
        self.counter = self.max.wrapping_sub(u16::from(value)).min(self.max);
    }

    /// Reloads a zero counter on trigger.
    pub fn trigger(&mut self) {
        if self.counter == 0 {
            self.counter = self.max;
        }
    }

    /// Clocks the counter; returns true when the channel must be disabled.
    pub fn clock(&mut self) -> bool {
        if self.enabled && self.counter > 0 {
            self.counter -= 1;
            return self.counter == 0;
        }
        false
    }

    /// Serializes the counter.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_u16(self.counter);
        w.write_bool(self.enabled);
    }

    /// Restores the counter.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.counter = r.read_u16()?.min(self.max);
        self.enabled = r.read_bool()?;
        Ok(())
    }
}
