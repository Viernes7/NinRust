//! Sprite (OBJ) evaluation and drawing for one line.

use super::tiles::decode_row;
use crate::ppu::layers::{LayerPixel, LineLayers};
use crate::ppu::{PpuMemory, PpuRegs};

/// Maximum sprites per line (range) and 8-pixel slivers per line (time).
const MAX_SPRITES: usize = 32;
const MAX_TILES: usize = 34;

/// Draws the sprites of `line` (1-based) into `out.obj` and sets the flags.
///
/// Sprites are evaluated from the OAM priority index; the first 32 in range
/// are kept and their tiles are loaded in reverse order (34 slivers at most),
/// so the sprite earliest in the list ends up on top.
pub(super) fn render_sprites(regs: &PpuRegs, mem: &PpuMemory, line: u32, out: &mut LineLayers) {
    let (small, large) = regs.obj_sizes();
    let first = usize::from(mem.oam_first_sprite());
    let mut list = [0usize; MAX_SPRITES];
    let mut count = 0;
    for k in 0..128 {
        let i = (first + k) & 127;
        let (x, y, _, _) = fields(mem, i);
        let (w, h) = size_of(mem, i, small, large);
        let row = (line as i32 - 1 - y) & 0xFF;
        if row >= h || x <= -w || x >= 256 {
            continue;
        }
        if count == MAX_SPRITES {
            out.range_over = true;
            break;
        }
        list[count] = i;
        count += 1;
    }
    let mut tiles = 0;
    for &i in list[..count].iter().rev() {
        draw_sprite(regs, mem, line, i, (small, large), &mut tiles, out);
    }
}

/// `(x, y, tile, attr)` of sprite `i`; `x` is 9-bit signed.
fn fields(mem: &PpuMemory, i: usize) -> (i32, i32, u32, u8) {
    let o = &mem.oam[i * 4..i * 4 + 4];
    let high = mem.oam[512 + i / 4] >> ((i % 4) * 2);
    let x = i32::from(o[0]) | (i32::from(high & 1) << 8);
    (
        if x >= 256 { x - 512 } else { x },
        i32::from(o[1]),
        u32::from(o[2]),
        o[3],
    )
}

fn size_of(mem: &PpuMemory, i: usize, small: (u8, u8), large: (u8, u8)) -> (i32, i32) {
    let big = (mem.oam[512 + i / 4] >> ((i % 4) * 2)) & 2 != 0;
    let (w, h) = if big { large } else { small };
    (i32::from(w), i32::from(h))
}

fn draw_sprite(
    regs: &PpuRegs,
    mem: &PpuMemory,
    line: u32,
    i: usize,
    sizes: ((u8, u8), (u8, u8)),
    tiles: &mut usize,
    out: &mut LineLayers,
) {
    let (x, y, tile, attr) = fields(mem, i);
    let (w, h) = size_of(mem, i, sizes.0, sizes.1);
    let mut row = (line as i32 - 1 - y) & 0xFF;
    if attr & 0x80 != 0 {
        row = h - 1 - row;
    }
    let hflip = attr & 0x40 != 0;
    let pal = (attr >> 1) & 7;
    let table = if attr & 1 != 0 {
        regs.obj_name_gap()
    } else {
        0
    };
    let base = usize::from(regs.obj_name_base()) + usize::from(table);
    let cols = w / 8;
    for col in 0..cols {
        let tx = x + col * 8;
        if tx <= -8 || tx >= 256 {
            continue;
        }
        *tiles += 1;
        if *tiles > MAX_TILES {
            out.time_over = true;
            continue;
        }
        let src = if hflip { cols - 1 - col } else { col } as u32;
        let chr =
            (tile.wrapping_add((row >> 3) as u32 * 16) & 0xF0) | (tile.wrapping_add(src) & 0x0F);
        let pixels = decode_row(&mem.vram, base + chr as usize * 16, 4, (row & 7) as usize);
        for p in 0..8 {
            let idx = pixels[if hflip { 7 - p } else { p }];
            let sx = tx + p as i32;
            if idx == 0 || !(0..256).contains(&sx) {
                continue;
            }
            out.obj[sx as usize] = LayerPixel {
                color: mem.cgram[128 + usize::from(pal) * 16 + usize::from(idx)],
                opaque: true,
                priority: (attr >> 4) & 3,
                math: pal >= 4,
            };
        }
    }
}
