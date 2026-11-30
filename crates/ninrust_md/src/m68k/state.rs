//! Save states.

use super::M68k;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl M68k {
    /// Writes the CPU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        for v in self.d {
            w.write_u32(v);
        }
        for v in self.a {
            w.write_u32(v);
        }
        w.write_u32(self.usp);
        w.write_u32(self.ssp);
        w.write_u32(self.pc);
        w.write_u16(self.sr);
        w.write_bool(self.stopped);
        w.write_bool(self.halted);
    }

    /// Restores state written by [`M68k::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for v in &mut self.d {
            *v = r.read_u32()?;
        }
        for v in &mut self.a {
            *v = r.read_u32()?;
        }
        self.usp = r.read_u32()?;
        self.ssp = r.read_u32()?;
        self.pc = r.read_u32()?;
        self.sr = r.read_u16()? & 0xA71F;
        self.stopped = r.read_bool()?;
        self.halted = r.read_bool()?;
        self.fault = None;
        self.pending = None;
        Ok(())
    }
}
