//! Save state support.

use super::Vdp;
use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{CoreError, CoreResult};

impl Vdp {
    /// Serialises the VDP (the output frame is not stored).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.pal);
        w.write_bytes(&self.regs.0);
        w.write_bytes(&self.mem.vram[..]);
        for &c in &self.mem.cram {
            w.write_u16(c);
        }
        for &v in &self.mem.vsram {
            w.write_u16(v);
        }
        w.write_u8(self.code);
        w.write_u16(self.addr);
        w.write_bool(self.pending);
        w.write_bool(self.fill_pending);
        match self.dma_request {
            Some(r) => {
                w.write_bool(true);
                w.write_u32(r.source);
                w.write_u32(r.words);
            }
            None => w.write_bool(false),
        }
        w.write_u32(self.dma_remaining);
        w.write_u8(self.dma_kind);
        w.write_u16(self.line);
        w.write_u8(self.hint_counter);
        for f in [
            self.vint_flag,
            self.vint_irq,
            self.hint_irq,
            self.sprite_overflow,
            self.sprite_collision,
            self.odd_frame,
        ] {
            w.write_bool(f);
        }
    }

    /// Restores the VDP from a save state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        if r.read_bool()? != self.pal {
            return Err(CoreError::StateMismatch("VDP region differs".into()));
        }
        r.read_into(&mut self.regs.0)?;
        r.read_into(&mut self.mem.vram[..])?;
        for c in &mut self.mem.cram {
            *c = r.read_u16()?;
        }
        for v in &mut self.mem.vsram {
            *v = r.read_u16()?;
        }
        self.code = r.read_u8()?;
        self.addr = r.read_u16()?;
        self.pending = r.read_bool()?;
        self.fill_pending = r.read_bool()?;
        self.dma_request = if r.read_bool()? {
            let source = r.read_u32()?;
            let words = r.read_u32()?;
            Some(super::DmaRequest { source, words })
        } else {
            None
        };
        self.dma_remaining = r.read_u32()?;
        self.dma_kind = r.read_u8()?;
        self.line = r.read_u16()?;
        if self.line >= self.lines_per_frame() {
            return Err(CoreError::StateCorrupted("VDP line out of range".into()));
        }
        self.hint_counter = r.read_u8()?;
        self.vint_flag = r.read_bool()?;
        self.vint_irq = r.read_bool()?;
        self.hint_irq = r.read_bool()?;
        self.sprite_overflow = r.read_bool()?;
        self.sprite_collision = r.read_bool()?;
        self.odd_frame = r.read_bool()?;
        Ok(())
    }
}
