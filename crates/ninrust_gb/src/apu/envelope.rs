//! Volume envelope shared by the square and noise channels.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Returns whether an NRx2 value keeps the channel DAC powered.
pub(super) fn dac_enabled(nrx2: u8) -> bool {
    nrx2 & 0xF8 != 0
}

/// Volume envelope unit (clocked by frame sequencer step 7).
#[derive(Debug, Clone, Default)]
pub(super) struct Envelope {
    initial: u8,
    add: bool,
    period: u8,
    /// Current 4-bit volume.
    pub volume: u8,
    timer: u8,
}

impl Envelope {
    /// Applies an NRx2 write (does not touch the running volume).
    pub fn write(&mut self, value: u8) {
        self.initial = value >> 4;
        self.add = value & 0x08 != 0;
        self.period = value & 0x07;
    }

    /// Reloads volume and timer on channel trigger.
    pub fn trigger(&mut self) {
        self.volume = self.initial;
        self.timer = self.period;
    }

    /// Clocks the envelope; a period of 0 leaves the volume unchanged.
    pub fn clock(&mut self) {
        if self.period == 0 {
            return;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.period;
            if self.add && self.volume < 15 {
                self.volume += 1;
            } else if !self.add && self.volume > 0 {
                self.volume -= 1;
            }
        }
    }

    /// Serializes the envelope.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_u8(self.initial);
        w.write_bool(self.add);
        w.write_u8(self.period);
        w.write_u8(self.volume);
        w.write_u8(self.timer);
    }

    /// Restores the envelope.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.initial = r.read_u8()? & 0x0F;
        self.add = r.read_bool()?;
        self.period = r.read_u8()? & 0x07;
        self.volume = r.read_u8()? & 0x0F;
        self.timer = r.read_u8()? & 0x07;
        Ok(())
    }
}
