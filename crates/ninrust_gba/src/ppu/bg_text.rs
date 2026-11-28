//! Text (tiled, scrolling) backgrounds.

use super::Ppu;
use super::line::{OPAQUE, WIDTH};
use super::memory::vram_index;

impl Ppu {
    /// Renders text BG `bg` for line `y`.
    pub(super) fn render_text(&mut self, bg: usize, y: usize) {
        let cnt = self.bgcnt(bg);
        let char_base = u32::from((cnt >> 2) & 3) * 0x4000;
        let screen_base = u32::from((cnt >> 8) & 0x1F) * 0x800;
        let color256 = cnt & 0x80 != 0;
        let size = (cnt >> 14) & 3;
        let hofs = usize::from(self.bg_hofs(bg));
        let vofs = usize::from(self.bg_vofs(bg));
        let width_mask = if size & 1 != 0 { 511 } else { 255 };
        let height_mask = if size & 2 != 0 { 511 } else { 255 };
        let py = (y + vofs) & height_mask;
        let mut line = [0u16; WIDTH];
        for (x, out) in line.iter_mut().enumerate() {
            let px = (x + hofs) & width_mask;
            let block = match size {
                0 => 0,
                1 => px >> 8,
                2 => py >> 8,
                _ => ((py >> 8) << 1) | (px >> 8),
            } as u32;
            let map = screen_base
                + block * 0x800
                + ((((py >> 3) & 31) * 32 + ((px >> 3) & 31)) as u32) * 2;
            let entry =
                self.vram[vram_index(map)] as u16 | (self.vram[vram_index(map + 1)] as u16) << 8;
            let tile = u32::from(entry & 0x3FF);
            let mut tx = (px & 7) as u32;
            let mut ty = (py & 7) as u32;
            if entry & 0x400 != 0 {
                tx = 7 - tx;
            }
            if entry & 0x800 != 0 {
                ty = 7 - ty;
            }
            let (idx, bank) = if color256 {
                let a = char_base + tile * 64 + ty * 8 + tx;
                (usize::from(self.vram[vram_index(a)]), 0)
            } else {
                let a = char_base + tile * 32 + ty * 4 + tx / 2;
                let b = self.vram[vram_index(a)];
                let n = if tx & 1 != 0 { b >> 4 } else { b & 15 };
                (usize::from(n), usize::from(entry >> 12) * 16)
            };
            if idx != 0 {
                *out = self.pal_color(bank + idx) | OPAQUE;
            }
        }
        self.set_layer(bg, line, (cnt & 3) as u8);
    }

    /// Stores a finished layer line.
    pub(super) fn set_layer(&mut self, bg: usize, px: [u16; WIDTH], priority: u8) {
        let l = &mut self.layers[bg];
        l.px = px;
        l.priority = priority;
        l.enabled = true;
    }
}
