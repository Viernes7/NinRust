//! A single timer channel.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

const PRESCALER_SHIFT: [u32; 4] = [0, 6, 8, 10];

/// One of the four hardware timers.
#[derive(Clone, Debug, Default)]
pub struct Timer {
    pub(super) reload: u16,
    pub(super) counter: u16,
    pub(super) control: u16,
    /// Cycles accumulated below one prescaler tick.
    prescaler_acc: u32,
}

impl Timer {
    pub(super) fn running(&self) -> bool {
        self.control & 0x80 != 0
    }

    pub(super) fn irq_enabled(&self) -> bool {
        self.control & 0x40 != 0
    }

    pub(super) fn cascade(&self) -> bool {
        self.control & 0x04 != 0
    }

    /// Writes TMxCNT_H; a 0 -> 1 transition of the start bit loads the counter.
    ///
    /// The real 2-cycle start delay is ignored.
    pub(super) fn write_control(&mut self, value: u16) {
        let was_running = self.running();
        self.control = value & 0xC7;
        if !was_running && self.running() {
            self.counter = self.reload;
            self.prescaler_acc = 0;
        }
    }

    /// Converts elapsed CPU cycles into prescaler ticks.
    pub(super) fn cycles_to_ticks(&mut self, cycles: u32) -> u64 {
        let shift = PRESCALER_SHIFT[(self.control & 3) as usize];
        let total = u64::from(self.prescaler_acc) + u64::from(cycles);
        self.prescaler_acc = (total & ((1u64 << shift) - 1)) as u32;
        total >> shift
    }

    /// Adds ticks to the counter and returns the number of overflows.
    pub(super) fn add_ticks(&mut self, ticks: u64) -> u32 {
        let to_overflow = 0x10000 - u64::from(self.counter);
        if ticks < to_overflow {
            self.counter += ticks as u16;
            return 0;
        }
        let rest = ticks - to_overflow;
        let period = 0x10000 - u64::from(self.reload);
        self.counter = (u64::from(self.reload) + rest % period) as u16;
        (1 + rest / period).min(u64::from(u32::MAX)) as u32
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_u16(self.reload);
        w.write_u16(self.counter);
        w.write_u16(self.control);
        w.write_u32(self.prescaler_acc);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.reload = r.read_u16()?;
        self.counter = r.read_u16()?;
        self.control = r.read_u16()? & 0xC7;
        self.prescaler_acc = r.read_u32()? & 0x3FF;
        Ok(())
    }
}
