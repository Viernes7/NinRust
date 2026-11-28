//! Bitmap backgrounds (modes 3, 4 and 5), drawn through the BG2 affine parameters.

use super::Ppu;
use super::line::{OPAQUE, WIDTH};

impl Ppu {
    /// Renders the BG2 bitmap of `mode` (3..=5) for line `y`.
    pub(super) fn render_bitmap(&mut self, mode: u16, _y: usize) {
        let (w, h) = if mode == 5 { (160, 128) } else { (240, 160) };
        let base = if mode >= 4 && self.dispcnt() & 0x10 != 0 {
            0xA000
        } else {
            0
        };
        let mut line = [0u16; WIDTH];
        for (x, out) in line.iter_mut().enumerate() {
            let (tx, ty) = self.affine_coords(0, x);
            if tx < 0 || ty < 0 || tx >= w || ty >= h {
                continue;
            }
            let i = (ty * w + tx) as usize;
            if mode == 4 {
                let idx = usize::from(self.vram[base + i]);
                if idx != 0 {
                    *out = self.pal_color(idx) | OPAQUE;
                }
            } else {
                let a = base + i * 2;
                let c = u16::from_le_bytes([self.vram[a], self.vram[a + 1]]);
                *out = (c & 0x7FFF) | OPAQUE;
            }
        }
        let prio = (self.bgcnt(2) & 3) as u8;
        self.set_layer(2, line, prio);
    }
}
