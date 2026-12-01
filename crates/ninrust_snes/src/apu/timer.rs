//! SPC700 timer: divider, 8-bit stage-2 counter against a target, 4-bit output counter.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// One of the three timers (T0/T1 divide by 128, T2 by 16).
pub(super) struct Timer {
    period: u32,
    enabled: bool,
    pub(super) target: u8,
    phase: u32,
    stage2: u16,
    counter: u8,
}

impl Timer {
    pub(super) fn new(period: u32) -> Self {
        Self {
            period,
            enabled: false,
            target: 0,
            phase: 0,
            stage2: 0,
            counter: 0,
        }
    }

    /// Enables/disables; a 0 to 1 transition restarts the counters.
    pub(super) fn set_enabled(&mut self, on: bool) {
        if on && !self.enabled {
            self.stage2 = 0;
            self.counter = 0;
        }
        self.enabled = on;
    }

    pub(super) fn advance(&mut self, cycles: u32) {
        self.phase += cycles;
        while self.phase >= self.period {
            self.phase -= self.period;
            if !self.enabled {
                continue;
            }
            self.stage2 += 1;
            let target = if self.target == 0 {
                256
            } else {
                u16::from(self.target)
            };
            if self.stage2 == target {
                self.stage2 = 0;
                self.counter = (self.counter + 1) & 15;
            }
        }
    }

    /// Reads and clears the 4-bit output counter.
    pub(super) fn take_counter(&mut self) -> u8 {
        std::mem::take(&mut self.counter)
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bool(self.enabled);
        w.write_u8(self.target);
        w.write_u32(self.phase);
        w.write_u16(self.stage2);
        w.write_u8(self.counter);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        self.target = r.read_u8()?;
        self.phase = r.read_u32()? % self.period;
        self.stage2 = r.read_u16()?;
        self.counter = r.read_u8()? & 15;
        Ok(())
    }
}
