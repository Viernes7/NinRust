//! Save state support for the bus and everything it owns.

use super::Bus;
use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Bus {
    /// Serialises RAMs, bus registers and every device (the mixer is stored separately, state version 4).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bytes(&self.work_ram[..]);
        w.write_bytes(&self.z80_ram[..]);
        w.write_u32(self.bank);
        w.write_bool(self.busreq);
        w.write_bool(self.reset_held);
        w.write_bool(self.reset_pending);
        w.write_bool(self.z80_int);
        w.write_u32(self.mclk_in_line);
        w.write_u32(self.stall);
        self.io.save_state(w);
        self.vdp.save_state(w);
        self.ym2612.save_state(w);
        self.psg.save_state(w);
        self.cart.save_state(w);
    }

    /// Restores the bus and its devices.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.work_ram[..])?;
        r.read_into(&mut self.z80_ram[..])?;
        self.bank = r.read_u32()?;
        self.busreq = r.read_bool()?;
        self.reset_held = r.read_bool()?;
        self.reset_pending = r.read_bool()?;
        self.z80_int = r.read_bool()?;
        self.mclk_in_line = r.read_u32()?;
        self.stall = r.read_u32()?;
        self.io.load_state(r)?;
        self.vdp.load_state(r)?;
        self.ym2612.load_state(r)?;
        self.psg.load_state(r)?;
        self.cart.load_state(r)?;
        Ok(())
    }
}
