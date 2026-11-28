//! Save-state serialization (the frame buffer is not saved).

use super::Ppu;
use super::memory::{OAM_SIZE, PAL_SIZE, VRAM_SIZE};
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Ppu {
    /// Serializes memories, registers, references and timing.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bytes(&self.vram);
        w.write_bytes(&self.pal);
        w.write_bytes(&self.oam);
        for &r in &self.regs {
            w.write_u16(r);
        }
        for i in 0..2 {
            w.write_i32(self.ref_x[i]);
            w.write_i32(self.ref_y[i]);
        }
        w.write_u32(self.cycle);
        w.write_u32(self.line);
        w.write_u64(self.frame_count);
    }

    /// Restores the state written by [`Ppu::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.vram)?;
        r.read_into(&mut self.pal)?;
        r.read_into(&mut self.oam)?;
        debug_assert!(self.vram.len() == VRAM_SIZE && self.pal.len() == PAL_SIZE);
        debug_assert!(self.oam.len() == OAM_SIZE);
        for i in 0..self.regs.len() {
            self.regs[i] = r.read_u16()?;
        }
        for i in 0..2 {
            self.ref_x[i] = r.read_i32()?;
            self.ref_y[i] = r.read_i32()?;
        }
        self.cycle = r.read_u32()?;
        self.line = r.read_u32()?;
        self.frame_count = r.read_u64()?;
        Ok(())
    }
}
