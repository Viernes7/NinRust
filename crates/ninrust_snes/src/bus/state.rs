//! Bus save states.

use super::Bus;
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

impl Bus {
    /// Serializes the bus and every component in a fixed order.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.wram);
        w.write_u32(self.wram_addr);
        w.write_u8(self.mdr);
        w.write_u32(self.mclk_in_line);
        w.write_u16(self.line);
        w.write_u64(self.mclk_total);
        w.write_u64(self.apu_synced);
        w.write_u64(self.apu_acc);
        self.cart.save_state(w);
        self.ppu.save_state(w);
        self.apu.save_state(w);
        self.dma.save_state(w);
        self.io.save_state(w);
    }

    /// Restores the state written by [`Bus::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let wram = r.read_blob()?;
        if wram.len() != self.wram.len() {
            return Err(CoreError::StateMismatch("WRAM size differs".to_string()));
        }
        self.wram.copy_from_slice(wram);
        self.wram_addr = r.read_u32()? & 0x1FFFF;
        self.mdr = r.read_u8()?;
        self.mclk_in_line = r.read_u32()?;
        self.line = r.read_u16()?;
        self.mclk_total = r.read_u64()?;
        self.apu_synced = r.read_u64()?;
        self.apu_acc = r.read_u64()?;
        self.cart.load_state(r)?;
        self.ppu.load_state(r)?;
        self.apu.load_state(r)?;
        self.dma.load_state(r)?;
        self.io.load_state(r)
    }
}
