//! Mode 7: affine-transformed 1024x1024 background with optional EXTBG.

use super::tiles::direct_color;
use crate::ppu::layers::LayerPixel;
use crate::ppu::{PpuMemory, PpuRegs};

/// Recorte documentado: 13-bit signed value reduced to a 10-bit signed range.
fn clip(v: i32) -> i32 {
    if v & 0x2000 != 0 {
        v | !0x3FF
    } else {
        v & 0x3FF
    }
}

/// Renders mode 7 for `line` into BG1 (and BG2 when EXTBG is on).
pub(super) fn render_mode7(
    regs: &PpuRegs,
    mem: &PpuMemory,
    line: u32,
    bg: &mut [[LayerPixel; 512]; 4],
) {
    let (a, b) = (i32::from(regs.m7a), i32::from(regs.m7b));
    let (c, d) = (i32::from(regs.m7c), i32::from(regs.m7d));
    let (x0, y0) = (i32::from(regs.m7x), i32::from(regs.m7y));
    let cx = clip(i32::from(regs.m7hofs) - x0);
    let cy = clip(i32::from(regs.m7vofs) - y0);
    let sel = regs.m7sel;
    let line = line as i32;
    let y = if sel & 2 != 0 { 255 - line } else { line };
    let ox = ((a * cx) & !63) + ((b * cy) & !63) + ((b * y) & !63) + (x0 << 8);
    let oy = ((c * cx) & !63) + ((d * cy) & !63) + ((d * y) & !63) + (y0 << 8);
    let direct = regs.direct_color();
    let extbg = regs.extbg();
    #[allow(clippy::needless_range_loop)]
    for sx in 0..256usize {
        let x = if sel & 1 != 0 {
            255 - sx as i32
        } else {
            sx as i32
        };
        let mut px = (ox + a * x) >> 8;
        let mut py = (oy + c * x) >> 8;
        let mut tile0 = false;
        if (px | py) & !0x3FF != 0 {
            match sel >> 6 {
                0 | 1 => {}
                2 => continue,
                _ => tile0 = true,
            }
        }
        px &= 0x3FF;
        py &= 0x3FF;
        let tile = if tile0 {
            0
        } else {
            usize::from(mem.vram[((py >> 3) * 128 + (px >> 3)) as usize] & 0xFF)
        };
        let word = mem.vram[(tile * 64 + (py & 7) as usize * 8 + (px & 7) as usize) & 0x7FFF];
        let pix = (word >> 8) as u8;
        if pix != 0 {
            let color = if direct {
                direct_color(pix, 0)
            } else {
                mem.cgram[usize::from(pix)]
            };
            bg[0][sx] = LayerPixel {
                color,
                opaque: true,
                priority: 0,
                math: false,
            };
        }
        if extbg && pix & 0x7F != 0 {
            bg[1][sx] = LayerPixel {
                color: mem.cgram[usize::from(pix & 0x7F)],
                opaque: true,
                priority: pix >> 7,
                math: false,
            };
        }
    }
}
