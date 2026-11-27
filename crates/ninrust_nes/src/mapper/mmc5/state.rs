//! Save-state serialisation.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use super::Mmc5;
use crate::mapper::mirroring::Mirroring;

impl Mmc5 {
    pub(super) fn write_state(&self, w: &mut StateWriter) {
        w.write_u8(self.header_mirroring.to_u8());
        for v in [
            self.prg_mode,
            self.chr_mode,
            self.ram_protect_a,
            self.ram_protect_b,
            self.exram_mode,
            self.nt_map,
            self.fill_tile,
            self.fill_attr,
            self.chr_upper,
            self.split_ctrl,
            self.split_scroll,
            self.split_bank,
            self.irq_compare,
            self.scanline,
            self.nt_match,
            self.idle_cycles,
            self.tile_counter,
            self.ext_byte,
            self.split_row,
            self.split_col,
            self.split_fine_y,
            self.mult_a,
            self.mult_b,
        ] {
            w.write_u8(v);
        }
        w.write_bytes(&self.prg_regs);
        for v in self.chr_a.iter().chain(self.chr_b.iter()) {
            w.write_u16(*v);
        }
        w.write_u16(self.last_nt_addr);
        for b in [
            self.last_set_b,
            self.sprites_16,
            self.irq_enabled,
            self.irq_pending,
            self.in_frame,
            self.ext_active,
            self.split_active,
        ] {
            w.write_bool(b);
        }
        w.write_bytes(&self.exram);
    }

    pub(super) fn read_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.header_mirroring = Mirroring::from_u8(r.read_u8()?)
            .ok_or_else(|| CoreError::StateCorrupted("MMC5 mirroring id".into()))?;
        self.prg_mode = r.read_u8()? & 3;
        self.chr_mode = r.read_u8()? & 3;
        self.ram_protect_a = r.read_u8()?;
        self.ram_protect_b = r.read_u8()?;
        self.exram_mode = r.read_u8()? & 3;
        self.nt_map = r.read_u8()?;
        self.fill_tile = r.read_u8()?;
        self.fill_attr = r.read_u8()?;
        self.chr_upper = r.read_u8()?;
        self.split_ctrl = r.read_u8()?;
        self.split_scroll = r.read_u8()?;
        self.split_bank = r.read_u8()?;
        self.irq_compare = r.read_u8()?;
        self.scanline = r.read_u8()?;
        self.nt_match = r.read_u8()?;
        self.idle_cycles = r.read_u8()?;
        self.tile_counter = r.read_u8()?;
        self.ext_byte = r.read_u8()?;
        self.split_row = r.read_u8()?;
        self.split_col = r.read_u8()?;
        self.split_fine_y = r.read_u8()?;
        self.mult_a = r.read_u8()?;
        self.mult_b = r.read_u8()?;
        r.read_into(&mut self.prg_regs)?;
        for v in self.chr_a.iter_mut().chain(self.chr_b.iter_mut()) {
            *v = r.read_u16()?;
        }
        self.last_nt_addr = r.read_u16()?;
        self.last_set_b = r.read_bool()?;
        self.sprites_16 = r.read_bool()?;
        self.irq_enabled = r.read_bool()?;
        self.irq_pending = r.read_bool()?;
        self.in_frame = r.read_bool()?;
        self.ext_active = r.read_bool()?;
        self.split_active = r.read_bool()?;
        r.read_into(&mut self.exram)
    }
}
