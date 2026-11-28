//! Volume envelope shared by channels 1, 2 and 4.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Volume envelope unit (clocked at 64 Hz by the frame sequencer).
#[derive(Default)]
pub(super) struct Envelope {
    initial: u8,
    add: bool,
    period: u8,
    volume: u8,
    timer: u8,
}

impl Envelope {
    /// Writes the envelope register byte (initial volume, direction, period).
    pub(super) fn write(&mut self, v: u8) {
        self.initial = v >> 4;
        self.add = v & 8 != 0;
        self.period = v & 7;
    }

    /// The channel DAC is powered when the upper five bits are not all zero.
    pub(super) fn dac_on(&self) -> bool {
        self.initial != 0 || self.add
    }

    /// Reloads volume and timer on a channel trigger.
    pub(super) fn trigger(&mut self) {
        self.volume = self.initial;
        self.timer = if self.period == 0 { 8 } else { self.period };
    }

    /// Current volume 0..=15.
    pub(super) fn volume(&self) -> u8 {
        self.volume
    }

    /// One 64 Hz envelope clock.
    pub(super) fn clock(&mut self) {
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

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&[
            self.initial,
            u8::from(self.add),
            self.period,
            self.volume,
            self.timer,
        ]);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let b = r.read_bytes(5)?;
        self.initial = b[0] & 15;
        self.add = b[1] != 0;
        self.period = b[2] & 7;
        self.volume = b[3] & 15;
        self.timer = b[4] & 15;
        Ok(())
    }
}
