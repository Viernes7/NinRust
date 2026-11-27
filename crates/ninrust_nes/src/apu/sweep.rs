//! Pulse sweep unit.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Sweep unit; pulse 1 negates with ones' complement, pulse 2 with two's complement.
#[derive(Debug, Clone)]
pub struct Sweep {
    ones_complement: bool,
    enabled: bool,
    period: u8,
    negate: bool,
    shift: u8,
    reload: bool,
    divider: u8,
}

impl Sweep {
    /// Creates a sweep unit; `ones_complement` is true for pulse 1.
    pub fn new(ones_complement: bool) -> Self {
        Self {
            ones_complement,
            enabled: false,
            period: 0,
            negate: false,
            shift: 0,
            reload: false,
            divider: 0,
        }
    }

    /// Applies a write to $4001/$4005 (`EPPP NSSS`).
    pub fn write(&mut self, value: u8) {
        self.enabled = value & 0x80 != 0;
        self.period = (value >> 4) & 7;
        self.negate = value & 0x08 != 0;
        self.shift = value & 7;
        self.reload = true;
    }

    /// Target period for the given channel period.
    pub fn target(&self, period: u16) -> u16 {
        let change = period >> self.shift;
        if self.negate {
            period.saturating_sub(change + u16::from(self.ones_complement))
        } else {
            period.wrapping_add(change)
        }
    }

    /// True when the channel is muted by the sweep (period < 8 or target overflow).
    pub fn mutes(&self, period: u16) -> bool {
        period < 8 || self.target(period) > 0x7FF
    }

    /// Half-frame clock; may rewrite the channel `period`.
    pub fn clock(&mut self, period: &mut u16) {
        if self.divider == 0 && self.enabled && self.shift > 0 && !self.mutes(*period) {
            *period = self.target(*period);
        }
        if self.divider == 0 || self.reload {
            self.divider = self.period;
            self.reload = false;
        } else {
            self.divider -= 1;
        }
    }

    /// Serializes the unit.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_bool(self.enabled);
        w.write_u8(self.period);
        w.write_bool(self.negate);
        w.write_u8(self.shift);
        w.write_bool(self.reload);
        w.write_u8(self.divider);
    }

    /// Restores the unit.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        self.period = r.read_u8()? & 7;
        self.negate = r.read_bool()?;
        self.shift = r.read_u8()? & 7;
        self.reload = r.read_bool()?;
        self.divider = r.read_u8()? & 7;
        Ok(())
    }
}
