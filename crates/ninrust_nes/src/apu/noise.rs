//! Noise channel.

use super::envelope::Envelope;
use super::length::LengthCounter;
use super::tables::{NOISE_PERIODS, NOISE_PERIODS_PAL, noise_periods, table_index};
use crate::region::Region;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Noise channel ($400C-$400F).
#[derive(Debug, Clone)]
pub struct Noise {
    periods: &'static [u16; 16],
    envelope: Envelope,
    length: LengthCounter,
    short_mode: bool,
    period: u16,
    timer: u16,
    lfsr: u16,
}

fn other_table(own: &'static [u16; 16]) -> &'static [u16; 16] {
    if std::ptr::eq(own, &NOISE_PERIODS) {
        &NOISE_PERIODS_PAL
    } else {
        &NOISE_PERIODS
    }
}

impl Default for Noise {
    fn default() -> Self {
        Self::new()
    }
}

impl Noise {
    /// Creates a silent NTSC noise channel (LFSR = 1).
    pub fn new() -> Self {
        Self::with_region(Region::Ntsc)
    }

    /// Creates a silent noise channel using the period table of `region`.
    pub fn with_region(region: Region) -> Self {
        let periods = noise_periods(region);
        Self {
            periods,
            envelope: Envelope::new(),
            length: LengthCounter::new(),
            short_mode: false,
            period: periods[0],
            timer: 0,
            lfsr: 1,
        }
    }

    /// Writes register `reg` (0, 2 or 3) of the channel.
    pub fn write_register(&mut self, reg: u8, value: u8) {
        match reg & 3 {
            0 => {
                self.length.set_halt(value & 0x20 != 0);
                self.envelope.write_control(value);
            }
            2 => {
                self.short_mode = value & 0x80 != 0;
                self.period = self.periods[usize::from(value & 0x0F)];
            }
            3 => {
                self.length.load(value >> 3);
                self.envelope.restart();
            }
            _ => {}
        }
    }

    /// Enables or disables the channel through $4015.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.length.set_enabled(enabled);
    }

    /// True when the length counter is non-zero.
    pub fn length_active(&self) -> bool {
        self.length.is_active()
    }

    /// Current LFSR contents.
    pub fn lfsr(&self) -> u16 {
        self.lfsr
    }

    /// Advances the LFSR by one step.
    pub fn shift(&mut self) {
        let tap = if self.short_mode { 6 } else { 1 };
        let feedback = (self.lfsr ^ (self.lfsr >> tap)) & 1;
        self.lfsr = (self.lfsr >> 1) | (feedback << 14);
    }

    /// Timer clock; call every CPU cycle.
    pub fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period - 1;
            self.shift();
        } else {
            self.timer -= 1;
        }
    }

    /// Quarter-frame clock (envelope).
    pub fn clock_quarter(&mut self) {
        self.envelope.clock();
    }

    /// Half-frame clock (length counter).
    pub fn clock_half(&mut self) {
        self.length.clock();
    }

    /// Channel output (0-15).
    pub fn output(&self) -> u8 {
        if self.lfsr & 1 != 0 || !self.length.is_active() {
            0
        } else {
            self.envelope.output()
        }
    }

    /// Serializes the channel.
    pub fn save(&self, w: &mut StateWriter) {
        self.envelope.save(w);
        self.length.save(w);
        w.write_bool(self.short_mode);
        w.write_u16(self.period);
        w.write_u16(self.timer);
        w.write_u16(self.lfsr);
    }

    /// Restores the channel.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.envelope.load_state(r)?;
        self.length.load_state(r)?;
        self.short_mode = r.read_bool()?;
        // A state saved in the other region keeps its rate index.
        let period = r.read_u16()?;
        self.period = self.periods[table_index(self.periods, other_table(self.periods), period)];
        self.timer = r.read_u16()?.min(4067);
        self.lfsr = r.read_u16()? & 0x7FFF;
        if self.lfsr == 0 {
            self.lfsr = 1;
        }
        Ok(())
    }
}
