//! Nametable mapping, ExRAM nametables, extended attributes and the
//! vertical split screen.
//!
//! Split decisions: the split applies only in ExRAM modes 0/1 and while
//! in-frame (or for the two prefetched tiles of the next line). The tile
//! column comes from the nametable fetch count; the split row is
//! `(scanline + $5201) % 240`. $5130 upper bits also apply to the split
//! CHR bank.

use super::Mmc5;
use crate::mapper::memory::CartMemory;
use crate::mapper::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

impl Mmc5 {
    pub(super) fn best_effort_mirroring(&self) -> Mirroring {
        match self.nt_map {
            0x44 => Mirroring::Vertical,
            0x50 => Mirroring::Horizontal,
            0x00 => Mirroring::SingleScreenA,
            0x55 => Mirroring::SingleScreenB,
            _ => self.header_mirroring,
        }
    }

    fn quadrant_source(&self, addr: u16) -> u8 {
        (self.nt_map >> (((addr >> 10) & 3) * 2)) & 3
    }

    fn mapped_read(&self, mem: &CartMemory, addr: u16) -> u8 {
        let off = usize::from(addr & 0x3FF);
        match self.quadrant_source(addr) {
            s @ (0 | 1) => mem
                .ciram
                .get(usize::from(s) * 0x400 + off)
                .copied()
                .unwrap_or(0),
            2 if self.exram_mode < 2 => self.exram.get(off).copied().unwrap_or(0),
            2 => 0,
            _ if off < 0x3C0 => self.fill_tile,
            _ => (self.fill_attr & 3) * 0x55,
        }
    }

    pub(super) fn write_nametable(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        let off = usize::from(addr & 0x3FF);
        match self.quadrant_source(addr) {
            s @ (0 | 1) => {
                if let Some(slot) = mem.ciram.get_mut(usize::from(s) * 0x400 + off) {
                    *slot = value;
                }
            }
            2 if self.exram_mode < 2 => {
                if let Some(slot) = self.exram.get_mut(off) {
                    *slot = value;
                }
            }
            _ => {}
        }
    }

    pub(super) fn read_nametable(
        &mut self,
        mem: &mut CartMemory,
        addr: u16,
        kind: FetchKind,
    ) -> u8 {
        let off = usize::from(addr & 0x3FF);
        if kind != FetchKind::Background {
            return self.mapped_read(mem, addr);
        }
        if off < 0x3C0 {
            return self.tile_fetch(mem, addr, off);
        }
        if self.split_active {
            let i = 0x3C0 + usize::from(self.split_row >> 2) * 8 + usize::from(self.split_col >> 2);
            return self.exram.get(i).copied().unwrap_or(0);
        }
        if self.ext_active {
            return (self.ext_byte >> 6) * 0x55;
        }
        self.mapped_read(mem, addr)
    }

    fn in_split_region(&self, col: u8) -> bool {
        let threshold = self.split_ctrl & 0x1F;
        if self.split_ctrl & 0x40 != 0 {
            col >= threshold
        } else {
            col < threshold
        }
    }

    fn tile_fetch(&mut self, mem: &CartMemory, addr: u16, off: usize) -> u8 {
        let n = self.tile_counter;
        self.tile_counter = n.saturating_add(1);
        self.ext_active = false;
        self.split_active = false;
        let col = n & 31;
        let prefetch = n >= 32;
        let enabled = self.split_ctrl & 0x80 != 0 && self.exram_mode < 2;
        if enabled && self.in_split_region(col) && (self.in_frame || prefetch) {
            let line = if self.in_frame {
                u16::from(self.scanline) + u16::from(prefetch)
            } else {
                0
            };
            let y = (line + u16::from(self.split_scroll)) % 240;
            self.split_row = (y >> 3) as u8;
            self.split_col = col;
            self.split_fine_y = (y & 7) as u8;
            self.split_active = true;
            let i = usize::from(self.split_row) * 32 + usize::from(col);
            return self.exram.get(i).copied().unwrap_or(0);
        }
        if self.exram_mode == 1 {
            self.ext_active = true;
            self.ext_byte = self.exram.get(off).copied().unwrap_or(0);
        }
        self.mapped_read(mem, addr)
    }
}
