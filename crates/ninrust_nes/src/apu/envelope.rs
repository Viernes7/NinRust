//! Volume envelope shared by pulse and noise channels.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Envelope unit: decaying or constant volume.
#[derive(Debug, Clone, Default)]
pub struct Envelope {
    start: bool,
    looping: bool,
    constant: bool,
    volume: u8,
    divider: u8,
    decay: u8,
}

impl Envelope {
    /// Creates a silent envelope.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies the `--LC VVVV` control bits of $4000/$4004/$400C.
    pub fn write_control(&mut self, value: u8) {
        self.looping = value & 0x20 != 0;
        self.constant = value & 0x10 != 0;
        self.volume = value & 0x0F;
    }

    /// Marks the envelope to restart on the next quarter-frame clock.
    pub fn restart(&mut self) {
        self.start = true;
    }

    /// Quarter-frame clock.
    pub fn clock(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.volume;
        } else if self.divider == 0 {
            self.divider = self.volume;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.looping {
                self.decay = 15;
            }
        } else {
            self.divider -= 1;
        }
    }

    /// Current volume (0-15).
    pub fn output(&self) -> u8 {
        if self.constant {
            self.volume
        } else {
            self.decay
        }
    }

    /// Serializes the envelope.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_bool(self.start);
        w.write_bool(self.looping);
        w.write_bool(self.constant);
        w.write_u8(self.volume);
        w.write_u8(self.divider);
        w.write_u8(self.decay);
    }

    /// Restores the envelope.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.start = r.read_bool()?;
        self.looping = r.read_bool()?;
        self.constant = r.read_bool()?;
        self.volume = r.read_u8()? & 0x0F;
        self.divider = r.read_u8()? & 0x0F;
        self.decay = r.read_u8()? & 0x0F;
        Ok(())
    }
}
