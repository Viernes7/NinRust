//! Bus save-state serialisation.

use super::Bus;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Bus {
    /// Serialises memories, devices and bus latches.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bytes(&self.ewram);
        w.write_bytes(&self.iwram);
        self.ppu.save_state(w);
        self.apu.save_state(w);
        self.cart.save_state(w);
        self.dma.save_state(w);
        self.timers.save_state(w);
        self.irq.save_state(w);
        self.keypad.save_state(w);
        w.write_u16(self.waitcnt);
        w.write_u8(self.postflg);
        w.write_u32(self.memctrl);
        for &s in &self.serial {
            w.write_u16(s);
        }
        w.write_bool(self.halted);
        w.write_u32(self.last_fetch_addr);
        w.write_u32(self.last_fetch);
        w.write_u32(self.bios_latch);
        w.write_bool(self.key_irq_prev);
        w.write_u64(self.total_cycles);
    }

    /// Restores the state written by [`Bus::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.ewram)?;
        r.read_into(&mut self.iwram)?;
        self.ppu.load_state(r)?;
        self.apu.load_state(r)?;
        self.cart.load_state(r)?;
        self.dma.load_state(r)?;
        self.timers.load_state(r)?;
        self.irq.load_state(r)?;
        self.keypad.load_state(r)?;
        self.waitcnt = r.read_u16()? & 0x7FFF;
        self.postflg = r.read_u8()?;
        self.memctrl = r.read_u32()?;
        for s in &mut self.serial {
            *s = r.read_u16()?;
        }
        self.halted = r.read_bool()?;
        self.last_fetch_addr = r.read_u32()?;
        self.last_fetch = r.read_u32()?;
        self.bios_latch = r.read_u32()?;
        self.key_irq_prev = r.read_bool()?;
        self.total_cycles = r.read_u64()?;
        self.pending = 0;
        self.frame_done = false;
        Ok(())
    }
}
