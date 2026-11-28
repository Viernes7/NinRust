//! Sprite texel lookup (tile addressing, flips, affine transform).

use super::Ppu;
use super::memory::vram_index;
use super::obj::Sprite;

impl Ppu {
    /// Color of sprite texel for box position (`sx`, `dy`), or `None` if transparent/hidden.
    pub(super) fn sprite_texel(
        &self,
        s: &Sprite,
        sx: i32,
        dy: i32,
        bw: i32,
        bh: i32,
    ) -> Option<u16> {
        let (mut tx, mut ty);
        if s.affine {
            let (dx, ddy) = (sx - bw / 2, dy - bh / 2);
            let p = &s.params;
            tx = ((p[0] * dx + p[1] * ddy) >> 8) + s.w / 2;
            ty = ((p[2] * dx + p[3] * ddy) >> 8) + s.h / 2;
            if tx < 0 || ty < 0 || tx >= s.w || ty >= s.h {
                return None;
            }
        } else {
            tx = sx;
            ty = dy;
            if s.hflip {
                tx = s.w - 1 - tx;
            }
            if s.vflip {
                ty = s.h - 1 - ty;
            }
        }
        let tile_row = (ty >> 3) as u32;
        let tile_col = (tx >> 3) as u32;
        let one_d = self.dispcnt() & 0x40 != 0;
        let stride = if one_d { (s.w >> 3) as u32 } else { 32 };
        let unit = if s.color256 { 2 } else { 1 };
        let tile = (u32::from(s.a2 & 0x3FF)
            + tile_row * stride * if one_d { unit } else { 1 }
            + tile_col * unit)
            & 0x3FF;
        if self.dispcnt() & 7 >= 3 && tile < 512 {
            return None;
        }
        let base = 0x1_0000 + tile * 32;
        let (px, py) = ((tx & 7) as u32, (ty & 7) as u32);
        if s.color256 {
            let idx = self.vram[vram_index(base + py * 8 + px)];
            (idx != 0).then(|| self.pal_color(256 + usize::from(idx)))
        } else {
            let b = self.vram[vram_index(base + py * 4 + px / 2)];
            let n = if px & 1 != 0 { b >> 4 } else { b & 15 };
            (n != 0).then(|| self.pal_color(256 + usize::from(s.a2 >> 12) * 16 + usize::from(n)))
        }
    }
}
