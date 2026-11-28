//! Rotation/scaling backgrounds (BG2 and BG3 in modes 1 and 2).

use super::Ppu;
use super::line::{OPAQUE, WIDTH};
use super::memory::vram_index;

impl Ppu {
    /// Texture coordinates (integer pixels) for screen column `x` of the affine layer `a`.
    pub(super) fn affine_coords(&self, a: usize, x: usize) -> (i32, i32) {
        let pa = i32::from(self.affine_param(a, 0));
        let pc = i32::from(self.affine_param(a, 2));
        let x = x as i32;
        (
            self.ref_x[a].wrapping_add(pa.wrapping_mul(x)) >> 8,
            self.ref_y[a].wrapping_add(pc.wrapping_mul(x)) >> 8,
        )
    }

    /// Renders affine layer `a` (0 = BG2, 1 = BG3) for line `y`.
    pub(super) fn render_affine(&mut self, a: usize, _y: usize) {
        let bg = a + 2;
        let cnt = self.bgcnt(bg);
        let char_base = u32::from((cnt >> 2) & 3) * 0x4000;
        let screen_base = u32::from((cnt >> 8) & 0x1F) * 0x800;
        let wrap = cnt & 0x2000 != 0;
        let size = 128i32 << ((cnt >> 14) & 3);
        let tiles_per_row = (size >> 3) as u32;
        let mut line = [0u16; WIDTH];
        for (x, out) in line.iter_mut().enumerate() {
            let (mut tx, mut ty) = self.affine_coords(a, x);
            if wrap {
                tx &= size - 1;
                ty &= size - 1;
            } else if tx < 0 || ty < 0 || tx >= size || ty >= size {
                continue;
            }
            let map = screen_base + (ty as u32 >> 3) * tiles_per_row + (tx as u32 >> 3);
            let tile = u32::from(self.vram[vram_index(map)]);
            let addr = char_base + tile * 64 + (ty as u32 & 7) * 8 + (tx as u32 & 7);
            let idx = usize::from(self.vram[vram_index(addr)]);
            if idx != 0 {
                *out = self.pal_color(idx) | OPAQUE;
            }
        }
        self.set_layer(bg, line, (cnt & 3) as u8);
    }
}
