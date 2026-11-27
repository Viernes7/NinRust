//! Pixel composition: background, sprites, priority and sprite-0 hit.

use super::Ppu;
use super::palette::rgba;
use super::registers::palette_index;

impl Ppu {
    /// Background pixel: (2-bit color, 2-bit palette); color 0 is transparent.
    fn background_pixel(&self, x: u16) -> (u8, u8) {
        if self.mask & 0x08 == 0 || (x < 8 && self.mask & 0x02 == 0) {
            return (0, 0);
        }
        let bit = 15 - u32::from(self.x);
        let px = ((((self.bg_hi >> bit) & 1) << 1) | ((self.bg_lo >> bit) & 1)) as u8;
        let pal = ((((self.at_hi >> bit) & 1) << 1) | ((self.at_lo >> bit) & 1)) as u8;
        (px, pal)
    }

    /// First opaque sprite pixel at `x`: (color, attribute, is sprite 0).
    fn sprite_pixel(&self, x: u16) -> (u8, u8, bool) {
        if self.mask & 0x10 == 0 || (x < 8 && self.mask & 0x04 == 0) {
            return (0, 0, false);
        }
        for i in 0..usize::from(self.spr_count.min(8)) {
            let (Some(&sx), Some(&lo), Some(&hi), Some(&attr)) = (
                self.spr_x.get(i),
                self.spr_lo.get(i),
                self.spr_hi.get(i),
                self.spr_attr.get(i),
            ) else {
                continue;
            };
            let Some(offset) = x.checked_sub(u16::from(sx)) else {
                continue;
            };
            if offset >= 8 {
                continue;
            }
            let bit = 7 - offset;
            let px = (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1);
            if px != 0 {
                return (px, attr, i == 0 && self.spr_zero);
            }
        }
        (0, 0, false)
    }

    /// Draws the pixel for the current dot (1-256, lines 0-239).
    pub(super) fn draw_pixel(&mut self) {
        let x = self.dot - 1;
        let (bg, bg_pal) = self.background_pixel(x);
        let (sp, sp_attr, is_zero) = self.sprite_pixel(x);
        if is_zero && bg != 0 && x != 255 && !self.sprite0_hit {
            self.sprite0_hit = true;
        }
        let sprite_wins = sp != 0 && (bg == 0 || sp_attr & 0x20 == 0);
        let index = if sprite_wins {
            0x10 | ((sp_attr & 3) << 2) | sp
        } else if bg != 0 {
            (bg_pal << 2) | bg
        } else {
            0
        };
        let color = self.palette.get(usize::from(index)).copied().unwrap_or(0);
        self.put_pixel(x, color);
    }

    /// Draws the pixel for the current dot with rendering disabled.
    pub(super) fn draw_backdrop_pixel(&mut self) {
        let addr = self.v & 0x3FFF;
        let index = if addr >= 0x3F00 {
            palette_index(addr)
        } else {
            0
        };
        let color = self.palette.get(index).copied().unwrap_or(0);
        self.put_pixel(self.dot - 1, color);
    }

    fn put_pixel(&mut self, x: u16, color: u8) {
        let rgb = rgba(color, self.mask, self.region.is_pal());
        self.frame
            .set_pixel(u32::from(x), u32::from(self.scanline), rgb);
    }
}
