//! Sprite evaluation and sprite pattern fetches (dots 257-320).
//!
//! Evaluation runs at once at dot 257 for the *next* line. The hardware
//! overflow bug (diagonal scan after 8 sprites) is implemented, but the
//! overflow flag is set at dot 257 instead of at its exact dot.

use super::Ppu;
use super::bus::{FetchKind, PpuBus};

impl Ppu {
    /// Sprite height from PPUCTRL bit 5.
    pub(super) fn sprite_height(&self) -> u16 {
        if self.ctrl & 0x20 != 0 { 16 } else { 8 }
    }

    /// Fills secondary OAM with the sprites that appear on the next line.
    fn evaluate_sprites(&mut self) {
        self.sec_oam = [0xFF; 32];
        self.sec_count = 0;
        self.sec_zero = false;
        if self.scanline >= 240 {
            return;
        }
        let height = self.sprite_height();
        let line = self.scanline;
        let mut n = 0usize;
        while n < 64 && self.sec_count < 8 {
            let y = u16::from(self.oam[n * 4]);
            if line.wrapping_sub(y) < height {
                let slot = usize::from(self.sec_count) * 4;
                self.sec_oam[slot..slot + 4].copy_from_slice(&self.oam[n * 4..n * 4 + 4]);
                self.sec_zero |= n == 0;
                self.sec_count += 1;
            }
            n += 1;
        }
        // Overflow search with the hardware bug: m advances with n.
        let mut m = 0usize;
        while n < 64 {
            let y = u16::from(self.oam[(n * 4 + m) & 0xFF]);
            if line.wrapping_sub(y) < height {
                self.overflow = true;
                break;
            }
            n += 1;
            m = (m + 1) & 3;
        }
    }

    /// Address of a pattern byte for slot `slot` (low plane); add 8 for high.
    fn sprite_pattern_addr(&self, slot: usize) -> u16 {
        let tall = self.ctrl & 0x20 != 0;
        if slot >= usize::from(self.sec_count) {
            // Empty slot: dummy fetch of tile $FF.
            return if tall {
                0x1000 | 0x0FE0
            } else {
                (u16::from(self.ctrl & 0x08) << 9) | 0x0FF0
            };
        }
        let base = slot * 4;
        let y = u16::from(self.sec_oam[base]);
        let tile = u16::from(self.sec_oam[base + 1]);
        let attr = self.sec_oam[base + 2];
        let height = self.sprite_height();
        let mut row = self.scanline.wrapping_sub(y) & (height - 1);
        if attr & 0x80 != 0 {
            row = height - 1 - row;
        }
        if tall {
            let mut tile_index = tile & 0xFE;
            if row >= 8 {
                tile_index += 1;
                row -= 8;
            }
            ((tile & 1) << 12) | (tile_index << 4) | row
        } else {
            (u16::from(self.ctrl & 0x08) << 9) | (tile << 4) | row
        }
    }

    /// Work of the sprite pipeline on dots 257-320.
    pub(super) fn sprite_step<B: PpuBus>(&mut self, bus: &mut B) {
        let dot = self.dot;
        self.oam_addr = 0;
        if dot == 257 {
            self.evaluate_sprites();
            self.spr_count = self.sec_count;
            self.spr_zero = self.sec_zero;
        }
        let slot = usize::from((dot - 257) >> 3);
        match dot & 7 {
            // Garbage nametable fetches, as on hardware. With sprites at $1000
            // the raw A12 line rises once per slot (8 times per line); the
            // MMC3 filters these short low pulses (fewer than 3 CPU cycles).
            1 | 3 => {
                bus.ppu_read(0x2000 | (self.v & 0x0FFF), FetchKind::Sprite);
            }
            5 => {
                let addr = self.sprite_pattern_addr(slot);
                let data = bus.ppu_read(addr, FetchKind::Sprite);
                self.store_sprite_plane(slot, data, false);
            }
            7 => {
                let addr = self.sprite_pattern_addr(slot).wrapping_add(8);
                let data = bus.ppu_read(addr, FetchKind::Sprite);
                self.store_sprite_plane(slot, data, true);
            }
            _ => {}
        }
    }

    /// Stores one fetched pattern plane (flipped horizontally if needed).
    fn store_sprite_plane(&mut self, slot: usize, data: u8, high: bool) {
        let real = slot < usize::from(self.sec_count);
        let attr = self.sec_oam.get(slot * 4 + 2).copied().unwrap_or(0);
        let value = match (real, attr & 0x40 != 0) {
            (false, _) => 0,
            (true, true) => data.reverse_bits(),
            (true, false) => data,
        };
        let plane = if high {
            &mut self.spr_hi
        } else {
            &mut self.spr_lo
        };
        if let Some(p) = plane.get_mut(slot) {
            *p = value;
        }
        if high {
            let x = self.sec_oam.get(slot * 4 + 3).copied().unwrap_or(0xFF);
            if let (Some(a), Some(px)) = (self.spr_attr.get_mut(slot), self.spr_x.get_mut(slot)) {
                *a = attr;
                *px = x;
            }
        }
    }
}
