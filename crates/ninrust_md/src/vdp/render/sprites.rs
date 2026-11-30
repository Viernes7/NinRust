//! Sprite list walk and line drawing.

use super::planes::pattern_nibble;
use super::{LayerLine, LineFlags};
use crate::vdp::{VdpMemory, VdpRegs};

/// A sprite that intersects the current line.
#[derive(Clone, Copy, Default)]
struct LineSprite {
    attr: u16,
    x: i32,
    rel_y: u32,
    hcells: u32,
    vcells: u32,
}

/// Walks the sprite list and draws the sprites of `line` into `out`.
pub(super) fn render_sprites(
    regs: &VdpRegs,
    mem: &VdpMemory,
    line: u16,
    out: &mut LayerLine,
) -> LineFlags {
    let mut flags = LineFlags::default();
    let h40 = regs.h40();
    let (max_total, max_line, max_px): (usize, usize, u32) =
        if h40 { (80, 20, 320) } else { (64, 16, 256) };
    let il2 = regs.interlace_mode() == 3;
    let cell_h: u32 = if il2 { 16 } else { 8 };
    let (y, y_off) = if il2 {
        (i32::from(line) * 2, 256)
    } else {
        (i32::from(line), 128)
    };
    let base = u32::from(regs.sprite_table_addr());
    let mut list = [LineSprite::default(); 20];
    let mut count = 0usize;
    let mut pixels = 0u32;
    let mut index = 0usize;
    for _ in 0..max_total {
        let at = |n: u32| mem.read_vram_word(((base + index as u32 * 8 + n) & 0xFFFF) as u16);
        let sy = i32::from(at(0) & 0x3FF);
        let size = at(2);
        let hcells = u32::from((size >> 10) & 3) + 1;
        let vcells = u32::from((size >> 8) & 3) + 1;
        let rel = y + y_off - sy;
        if rel >= 0 && (rel as u32) < vcells * cell_h {
            let raw_x = at(6) & 0x1FF;
            if raw_x == 0 && count > 0 {
                break; // an X = 0 sprite masks the rest of the line
            }
            if count == max_line || pixels + hcells * 8 > max_px {
                flags.sprite_overflow = true;
                break;
            }
            list[count] = LineSprite {
                attr: at(4),
                x: i32::from(raw_x) - 128,
                rel_y: rel as u32,
                hcells,
                vcells,
            };
            count += 1;
            pixels += hcells * 8;
        }
        let link = usize::from(size & 0x7F);
        if link == 0 || link >= max_total {
            break;
        }
        index = link;
    }
    let width = regs.screen_width() as i32;
    for spr in &list[..count] {
        draw_sprite(mem, spr, il2, width, out, &mut flags);
    }
    flags
}

fn draw_sprite(
    mem: &VdpMemory,
    spr: &LineSprite,
    il2: bool,
    width: i32,
    out: &mut LayerLine,
    flags: &mut LineFlags,
) {
    let cell_h: u32 = if il2 { 16 } else { 8 };
    let attr = spr.attr;
    let ry = if attr & 0x1000 != 0 {
        spr.vcells * cell_h - 1 - spr.rel_y
    } else {
        spr.rel_y
    };
    let (cy, py) = (ry / cell_h, ry % cell_h);
    let pal = ((attr >> 13) & 3) as u8;
    let prio = ((attr >> 15) & 1) as u8;
    for dx in 0..spr.hcells * 8 {
        let sx = spr.x + dx as i32;
        if sx < 0 || sx >= width {
            continue;
        }
        let (cx, px) = if attr & 0x0800 != 0 {
            (spr.hcells - 1 - dx / 8, 7 - dx % 8)
        } else {
            (dx / 8, dx % 8)
        };
        let tile = (attr & 0x7FF).wrapping_add((cx * spr.vcells + cy) as u16);
        let nib = pattern_nibble(mem, tile, py, px, il2);
        if nib == 0 {
            continue;
        }
        let slot = &mut out[sx as usize];
        if *slot != 0 {
            flags.sprite_collision = true;
        } else {
            *slot = 0x80 | prio << 6 | pal << 4 | nib;
        }
    }
}
