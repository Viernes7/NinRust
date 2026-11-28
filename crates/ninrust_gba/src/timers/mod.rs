//! The four GBA timers (TMxCNT_L / TMxCNT_H at 0x100 + 4x).
//!
//! Time is advanced in bulk with [`Timers::step`], which is O(1) per call
//! regardless of the number of cycles (several overflows may happen at once).
//! The hardware 2-cycle delay after starting a timer is not modelled.

mod timer;

#[cfg(test)]
mod tests_timers;

use crate::irq::IRQ_TIMER0;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};
use timer::Timer;

/// Result of advancing the timers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimerEvents {
    /// Overflow count of each timer during the step.
    pub overflows: [u32; 4],
    /// IRQ_TIMERx bits to request (overflow with the IRQ enable bit set).
    pub irq: u16,
}

/// The timer bank.
#[derive(Clone, Debug, Default)]
pub struct Timers {
    timers: [Timer; 4],
}

impl Timers {
    /// Creates stopped timers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances all timers by `cycles` CPU cycles.
    pub fn step(&mut self, cycles: u32) -> TimerEvents {
        let mut ev = TimerEvents::default();
        let mut prev_overflows = 0u32;
        for i in 0..4 {
            let t = &mut self.timers[i];
            let mut n = 0;
            if t.running() {
                let ticks = if i > 0 && t.cascade() {
                    u64::from(prev_overflows)
                } else {
                    t.cycles_to_ticks(cycles)
                };
                if ticks > 0 {
                    n = t.add_ticks(ticks);
                }
            }
            if n > 0 && t.irq_enabled() {
                ev.irq |= IRQ_TIMER0 << i;
            }
            ev.overflows[i] = n;
            prev_overflows = n;
        }
        ev
    }

    /// Reads a halfword register (offset from 0x04000000).
    pub fn read_io16(&self, offset: u32) -> u16 {
        let off = offset & !1;
        if !(0x100..0x110).contains(&off) {
            return 0;
        }
        let t = &self.timers[((off - 0x100) >> 2) as usize];
        if off & 2 == 0 { t.counter } else { t.control }
    }

    /// Reads a byte register.
    pub fn read_io8(&self, offset: u32) -> u8 {
        let v = self.read_io16(offset);
        if offset & 1 == 0 {
            v as u8
        } else {
            (v >> 8) as u8
        }
    }

    /// Writes a halfword register (CNT_L sets the reload value).
    pub fn write_io16(&mut self, offset: u32, value: u16) {
        let off = offset & !1;
        if !(0x100..0x110).contains(&off) {
            return;
        }
        let t = &mut self.timers[((off - 0x100) >> 2) as usize];
        if off & 2 == 0 {
            t.reload = value;
        } else {
            t.write_control(value);
        }
    }

    /// Writes a byte register (merged into the halfword).
    pub fn write_io8(&mut self, offset: u32, value: u8) {
        let base = offset & !1;
        let shift = (offset & 1) * 8;
        let off = base;
        if !(0x100..0x110).contains(&off) {
            return;
        }
        let t = &self.timers[((off - 0x100) >> 2) as usize];
        // CNT_L merges with the reload value, not the live counter.
        let cur = if off & 2 == 0 { t.reload } else { t.control };
        self.write_io16(base, (cur & !(0xFF << shift)) | (u16::from(value) << shift));
    }

    /// Serializes all timers.
    pub fn save_state(&self, w: &mut StateWriter) {
        for t in &self.timers {
            t.save(w);
        }
    }

    /// Restores all timers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for t in &mut self.timers {
            t.load(r)?;
        }
        Ok(())
    }
}
