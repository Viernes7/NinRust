//! Length counter shared by pulse, triangle and noise channels.

use super::tables::LENGTH_TABLE;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Length counter: silences a channel after a programmed duration.
#[derive(Debug, Clone, Default)]
pub struct LengthCounter {
    value: u8,
    halt: bool,
    enabled: bool,
}

impl LengthCounter {
    /// Creates a disabled, empty counter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the halt flag (also the envelope loop / triangle control flag).
    pub fn set_halt(&mut self, halt: bool) {
        self.halt = halt;
    }

    /// Enables or disables the counter (from $4015); disabling clears it.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.value = 0;
        }
    }

    /// Loads the counter from the length table when the channel is enabled.
    pub fn load(&mut self, index: u8) {
        if self.enabled {
            self.value = LENGTH_TABLE[usize::from(index & 0x1F)];
        }
    }

    /// Half-frame clock.
    pub fn clock(&mut self) {
        if !self.halt && self.value > 0 {
            self.value -= 1;
        }
    }

    /// Current counter value.
    pub fn value(&self) -> u8 {
        self.value
    }

    /// True when the counter is non-zero.
    pub fn is_active(&self) -> bool {
        self.value > 0
    }

    /// Serializes the counter.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_u8(self.value);
        w.write_bool(self.halt);
        w.write_bool(self.enabled);
    }

    /// Restores the counter.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.value = r.read_u8()?;
        self.halt = r.read_bool()?;
        self.enabled = r.read_bool()?;
        Ok(())
    }
}
