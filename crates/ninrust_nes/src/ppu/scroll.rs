//! Loopy VRAM address arithmetic (`v` and `t` registers).

use super::Ppu;

impl Ppu {
    /// Coarse X increment with horizontal nametable wrap.
    pub(super) fn increment_coarse_x(&mut self) {
        if self.v & 0x001F == 31 {
            self.v &= !0x001F;
            self.v ^= 0x0400;
        } else {
            self.v = self.v.wrapping_add(1);
        }
    }

    /// Fine/coarse Y increment with vertical nametable wrap.
    pub(super) fn increment_y(&mut self) {
        if self.v & 0x7000 != 0x7000 {
            self.v = self.v.wrapping_add(0x1000);
            return;
        }
        self.v &= !0x7000;
        let mut y = (self.v & 0x03E0) >> 5;
        if y == 29 {
            y = 0;
            self.v ^= 0x0800;
        } else if y == 31 {
            y = 0;
        } else {
            y += 1;
        }
        self.v = (self.v & !0x03E0) | (y << 5);
    }

    /// Copies the horizontal bits of `t` into `v`.
    pub(super) fn copy_horizontal(&mut self) {
        self.v = (self.v & !0x041F) | (self.t & 0x041F);
    }

    /// Copies the vertical bits of `t` into `v`.
    pub(super) fn copy_vertical(&mut self) {
        self.v = (self.v & !0x7BE0) | (self.t & 0x7BE0);
    }

    /// True while the PPU is fetching (visible or pre-render line, rendering
    /// enabled).
    pub(super) fn is_rendering_now(&self) -> bool {
        (self.scanline < 240 || self.scanline == self.pre_render_line) && self.rendering_enabled()
    }
}
