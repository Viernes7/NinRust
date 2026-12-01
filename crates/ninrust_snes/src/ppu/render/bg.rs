//! Tiled background rendering for modes 0-6 (2/4/8 bpp, 8x8 or 16x16 tiles).

use super::offset;
use super::tiles::{decode_row, direct_color};
use crate::ppu::layers::LayerPixel;
use crate::ppu::{PpuMemory, PpuRegs};

/// Reads a tilemap entry; `size` bit 0 = wide, bit 1 = tall (64 entries).
pub(super) fn map_entry(vram: &[u16; 0x8000], base: u16, size: u8, tx: u32, ty: u32) -> u16 {
    let wide = size & 1 != 0;
    let tall = size & 2 != 0;
    let x = tx & if wide { 63 } else { 31 };
    let y = ty & if tall { 63 } else { 31 };
    let mut addr = (y & 31) * 32 + (x & 31);
    if x & 32 != 0 {
        addr += 0x400;
    }
    if y & 32 != 0 {
        addr += if wide { 0x800 } else { 0x400 };
    }
    vram[(usize::from(base) + addr as usize) & 0x7FFF]
}

/// Per-background constants for one line.
struct Ctx<'a> {
    vram: &'a [u16; 0x8000],
    cgram: &'a [u16; 256],
    map_base: u16,
    map_size: u8,
    char_base: usize,
    bpp: u8,
    cw_shift: u32,
    ch_shift: u32,
    pal_base: u16,
    direct: bool,
}

impl Ctx<'_> {
    /// Draws `count` output pixels starting at `x0`, reading from scrolled
    /// coordinates `(sx0, sy)`; decodes one 8-pixel tile row at a time.
    fn draw_run(&self, out: &mut [LayerPixel; 512], x0: usize, count: usize, sx0: u32, sy: u32) {
        let (cw, ch) = (1u32 << self.cw_shift, 1u32 << self.ch_shift);
        let wpc = usize::from(self.bpp) * 4;
        let mut done = 0;
        while done < count {
            let sx = sx0 + done as u32;
            let entry = map_entry(
                self.vram,
                self.map_base,
                self.map_size,
                sx >> self.cw_shift,
                sy >> self.ch_shift,
            );
            let px = sx & (cw - 1);
            let py = sy & (ch - 1);
            let hflip = entry & 0x4000 != 0;
            let cx = if hflip { cw - 1 - px } else { px };
            let cy = if entry & 0x8000 != 0 { ch - 1 - py } else { py };
            let chr =
                (usize::from(entry & 0x3FF) + (cx >> 3) as usize + (cy >> 3) as usize * 16) & 0x3FF;
            let row = decode_row(
                self.vram,
                self.char_base + chr * wpc,
                self.bpp,
                (cy & 7) as usize,
            );
            let start = (px & 7) as usize;
            let take = (8 - start).min(count - done);
            let pal = ((entry >> 10) & 7) as u8;
            let priority = u8::from(entry & 0x2000 != 0);
            for i in 0..take {
                let col = if hflip { 7 - (start + i) } else { start + i };
                out[x0 + done + i] = self.pixel(row[col], pal, priority);
            }
            done += take;
        }
    }

    fn pixel(&self, idx: u8, pal: u8, priority: u8) -> LayerPixel {
        if idx == 0 {
            return LayerPixel::default();
        }
        let color = if self.direct {
            direct_color(idx, pal)
        } else {
            let index = match self.bpp {
                2 => self.pal_base + u16::from(pal) * 4 + u16::from(idx),
                4 => u16::from(pal) * 16 + u16::from(idx),
                _ => u16::from(idx),
            };
            self.cgram[usize::from(index & 0xFF)]
        };
        LayerPixel {
            color,
            opaque: true,
            priority,
            math: false,
        }
    }
}

/// Renders background `bg` (0..=3) of `bpp` bits for `line` (already
/// mosaic-adjusted) into `out`: 256 pixels, or 512 in modes 5/6.
pub(super) fn render_bg(
    regs: &PpuRegs,
    mem: &PpuMemory,
    bg: usize,
    bpp: u8,
    line: u32,
    out: &mut [LayerPixel; 512],
) {
    let mode = regs.mode();
    let hires = regs.hires_mode();
    let hs = u32::from(hires);
    let ctx = Ctx {
        vram: &mem.vram,
        cgram: &mem.cgram,
        map_base: regs.bg_map_base(bg),
        map_size: regs.bg_map_size(bg),
        char_base: usize::from(regs.bg_char_base(bg)),
        bpp,
        cw_shift: if hires || regs.bg_tile16(bg) { 4 } else { 3 },
        ch_shift: if regs.bg_tile16(bg) { 4 } else { 3 },
        pal_base: if mode == 0 { bg as u16 * 32 } else { 0 },
        direct: bpp == 8 && regs.direct_color() && matches!(mode, 3 | 4),
    };
    let width = 256usize << hs;
    let hofs = u32::from(regs.hofs(bg));
    let vofs = u32::from(regs.bg_vofs[bg]);
    if !(matches!(mode, 2 | 4 | 6) && bg < 2) {
        ctx.draw_run(out, 0, width, hofs << hs, line + vofs);
        return;
    }
    // Offset per tile: the first (partial) column keeps the normal scroll.
    let unit = 8usize << hs;
    let first = unit - (((hofs & 7) << hs) as usize);
    let (mut x, mut k) = (0usize, 0usize);
    while x < width {
        let w = (if k == 0 { first } else { unit }).min(width - x);
        let (h, v) = if k == 0 {
            (hofs, vofs)
        } else {
            offset::lookup(regs, mem, bg, k, hofs, vofs)
        };
        ctx.draw_run(out, x, w, h << hs, line + v);
        x += w;
        k += 1;
    }
}
