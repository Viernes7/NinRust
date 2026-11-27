//! Save-state serialization (the frame buffer is not saved).

use super::Ppu;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

impl Ppu {
    /// Serializes registers, latches, shifters, OAM, palette RAM and timing.
    pub fn save_state(&self, w: &mut StateWriter) {
        for b in [self.ctrl, self.mask, self.latch, self.read_buffer, self.x] {
            w.write_u8(b);
        }
        for b in [
            self.vblank,
            self.sprite0_hit,
            self.overflow,
            self.suppress_vblank,
            self.w,
            self.sec_zero,
            self.spr_zero,
            self.odd_frame,
            self.skip_armed,
            self.frame_ready,
        ] {
            w.write_bool(b);
        }
        w.write_u16(self.v);
        w.write_u16(self.t);
        w.write_bytes(&self.oam);
        w.write_u8(self.oam_addr);
        w.write_bytes(&self.sec_oam);
        w.write_u8(self.sec_count);
        w.write_bytes(&self.palette);
        for b in [
            self.nt_latch,
            self.at_latch,
            self.pat_lo_latch,
            self.pat_hi_latch,
        ] {
            w.write_u8(b);
        }
        for s in [self.bg_lo, self.bg_hi, self.at_lo, self.at_hi] {
            w.write_u16(s);
        }
        w.write_u8(self.spr_count);
        for a in [&self.spr_lo, &self.spr_hi, &self.spr_attr, &self.spr_x] {
            w.write_bytes(a);
        }
        w.write_u16(self.scanline);
        w.write_u16(self.dot);
        w.write_u64(self.frame_count);
    }

    /// Restores the state written by [`Ppu::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ctrl = r.read_u8()?;
        self.mask = r.read_u8()?;
        self.latch = r.read_u8()?;
        self.read_buffer = r.read_u8()?;
        self.x = r.read_u8()? & 7;
        self.vblank = r.read_bool()?;
        self.sprite0_hit = r.read_bool()?;
        self.overflow = r.read_bool()?;
        self.suppress_vblank = r.read_bool()?;
        self.w = r.read_bool()?;
        self.sec_zero = r.read_bool()?;
        self.spr_zero = r.read_bool()?;
        self.odd_frame = r.read_bool()?;
        self.skip_armed = r.read_bool()?;
        self.frame_ready = r.read_bool()?;
        self.v = r.read_u16()? & 0x7FFF;
        self.t = r.read_u16()? & 0x7FFF;
        r.read_into(&mut self.oam)?;
        self.oam_addr = r.read_u8()?;
        r.read_into(&mut self.sec_oam)?;
        self.sec_count = r.read_u8()?.min(8);
        r.read_into(&mut self.palette)?;
        self.nt_latch = r.read_u8()?;
        self.at_latch = r.read_u8()?;
        self.pat_lo_latch = r.read_u8()?;
        self.pat_hi_latch = r.read_u8()?;
        self.bg_lo = r.read_u16()?;
        self.bg_hi = r.read_u16()?;
        self.at_lo = r.read_u16()?;
        self.at_hi = r.read_u16()?;
        self.spr_count = r.read_u8()?.min(8);
        r.read_into(&mut self.spr_lo)?;
        r.read_into(&mut self.spr_hi)?;
        r.read_into(&mut self.spr_attr)?;
        r.read_into(&mut self.spr_x)?;
        self.scanline = r.read_u16()?.min(self.pre_render_line);
        self.dot = r.read_u16()?.min(340);
        self.frame_count = r.read_u64()?;
        Ok(())
    }
}
