//! Save-state serialisation of the PPU.

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::{Ppu, PpuMemory, PpuRegs};

impl PpuRegs {
    fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&[self.inidisp, self.obsel, self.bgmode, self.mosaic]);
        w.write_bytes(&self.bgsc);
        w.write_bytes(&self.bgnba);
        for v in self.bg_hofs.iter().chain(&self.bg_vofs) {
            w.write_u16(*v);
        }
        for v in [
            self.m7hofs,
            self.m7vofs,
            self.m7a,
            self.m7b,
            self.m7c,
            self.m7d,
            self.m7x,
            self.m7y,
        ] {
            w.write_i16(v);
        }
        w.write_bytes(&[self.vmain, self.m7sel]);
        w.write_bytes(&self.wsel);
        w.write_bytes(&self.wh);
        w.write_bytes(&[
            self.wbglog,
            self.wobjlog,
            self.tm,
            self.ts,
            self.tmw,
            self.tsw,
        ]);
        w.write_bytes(&[self.cgwsel, self.cgadsub]);
        w.write_bytes(&self.fixed);
        w.write_bytes(&[self.setini, self.bg_latch, self.m7_latch]);
    }

    fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let mut head = [0u8; 4];
        r.read_into(&mut head)?;
        [self.inidisp, self.obsel, self.bgmode, self.mosaic] = head;
        r.read_into(&mut self.bgsc)?;
        r.read_into(&mut self.bgnba)?;
        for v in self.bg_hofs.iter_mut().chain(self.bg_vofs.iter_mut()) {
            *v = r.read_u16()?;
        }
        for v in [
            &mut self.m7hofs,
            &mut self.m7vofs,
            &mut self.m7a,
            &mut self.m7b,
            &mut self.m7c,
            &mut self.m7d,
            &mut self.m7x,
            &mut self.m7y,
        ] {
            *v = r.read_i16()?;
        }
        self.vmain = r.read_u8()?;
        self.m7sel = r.read_u8()?;
        r.read_into(&mut self.wsel)?;
        r.read_into(&mut self.wh)?;
        self.wbglog = r.read_u8()?;
        self.wobjlog = r.read_u8()?;
        self.tm = r.read_u8()?;
        self.ts = r.read_u8()?;
        self.tmw = r.read_u8()?;
        self.tsw = r.read_u8()?;
        self.cgwsel = r.read_u8()?;
        self.cgadsub = r.read_u8()?;
        r.read_into(&mut self.fixed)?;
        self.setini = r.read_u8()?;
        self.bg_latch = r.read_u8()?;
        self.m7_latch = r.read_u8()?;
        Ok(())
    }
}

impl PpuMemory {
    fn save(&self, w: &mut StateWriter) {
        for word in self.vram.iter() {
            w.write_u16(*word);
        }
        for c in &self.cgram {
            w.write_u16(*c);
        }
        w.write_bytes(&self.oam);
        w.write_u16(self.vmadd);
        w.write_u16(self.vram_prefetch);
        w.write_u8(self.cgadd);
        w.write_u8(self.cg_latch);
        w.write_bool(self.cg_write_high);
        w.write_bool(self.cg_read_high);
        w.write_u16(self.oam_reload);
        w.write_bool(self.oam_rotate);
        w.write_u16(self.oam_addr);
        w.write_u8(self.oam_latch);
    }

    fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for word in self.vram.iter_mut() {
            *word = r.read_u16()?;
        }
        for c in &mut self.cgram {
            *c = r.read_u16()? & 0x7FFF;
        }
        r.read_into(&mut self.oam)?;
        self.vmadd = r.read_u16()?;
        self.vram_prefetch = r.read_u16()?;
        self.cgadd = r.read_u8()?;
        self.cg_latch = r.read_u8()?;
        self.cg_write_high = r.read_bool()?;
        self.cg_read_high = r.read_bool()?;
        self.oam_reload = r.read_u16()? & 0x1FF;
        self.oam_rotate = r.read_bool()?;
        self.oam_addr = r.read_u16()? & 0x3FF;
        self.oam_latch = r.read_u8()?;
        Ok(())
    }
}

impl Ppu {
    /// Writes registers, latches and memories (the frame is not saved).
    pub fn save_state(&self, w: &mut StateWriter) {
        self.regs.save(w);
        self.mem.save(w);
        w.write_u16(self.ophct);
        w.write_u16(self.opvct);
        for flag in [
            self.latched,
            self.hct_high,
            self.vct_high,
            self.range_over,
            self.time_over,
            self.field,
        ] {
            w.write_bool(flag);
        }
    }

    /// Restores the state written by `save_state`.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.regs.load(r)?;
        self.mem.load(r)?;
        self.ophct = r.read_u16()? & 0x1FF;
        self.opvct = r.read_u16()? & 0x1FF;
        self.latched = r.read_bool()?;
        self.hct_high = r.read_bool()?;
        self.vct_high = r.read_bool()?;
        self.range_over = r.read_bool()?;
        self.time_over = r.read_bool()?;
        self.field = r.read_bool()?;
        Ok(())
    }
}
