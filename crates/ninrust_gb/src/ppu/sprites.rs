//! Sprite (OBJ) scanline rendering.

use super::palette::map_color;
use super::registers::{LCDC_OBJ_TALL, Registers};
use crate::ppu::SCREEN_WIDTH;

const WIDTH: usize = SCREEN_WIDTH as usize;
const MAX_PER_LINE: usize = 10;
const FLAG_BG_PRIORITY: u8 = 0x80;
const FLAG_Y_FLIP: u8 = 0x40;
const FLAG_X_FLIP: u8 = 0x20;
const FLAG_PALETTE: u8 = 0x10;

/// Colour index of sprite pixel `(col, row)` for the given OAM entry.
fn sprite_pixel(vram: &[u8], entry: &[u8], tall: bool, col: u8, row: u8) -> u8 {
    let height: u8 = if tall { 16 } else { 8 };
    let flags = entry.get(3).copied().unwrap_or(0);
    let row = if flags & FLAG_Y_FLIP != 0 {
        height - 1 - row
    } else {
        row
    };
    let col = if flags & FLAG_X_FLIP != 0 {
        7 - col
    } else {
        col
    };
    let mut tile = entry.get(2).copied().unwrap_or(0);
    if tall {
        tile = (tile & 0xFE) | (row / 8);
    }
    let addr = usize::from(tile) * 16 + usize::from(row % 8) * 2;
    let lo = vram.get(addr).copied().unwrap_or(0);
    let hi = vram.get(addr + 1).copied().unwrap_or(0);
    let bit = 7 - col;
    (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
}

/// Draws the sprites of scanline `ly` over `shades`; `bg` holds the
/// background colour indices used for the BG-over-OBJ flag.
pub(super) fn render_line(
    oam: &[u8],
    vram: &[u8],
    regs: &Registers,
    ly: u8,
    bg: &[u8; WIDTH],
    shades: &mut [u8; WIDTH],
) {
    let tall = regs.has(LCDC_OBJ_TALL);
    let height: i16 = if tall { 16 } else { 8 };
    let mut selected = [0usize; MAX_PER_LINE];
    let mut count = 0;
    for (index, entry) in oam.chunks_exact(4).enumerate() {
        let top = i16::from(entry.first().copied().unwrap_or(0)) - 16;
        let line = i16::from(ly);
        if line >= top && line < top + height {
            if let Some(slot) = selected.get_mut(count) {
                *slot = index;
                count += 1;
            } else {
                break;
            }
        }
    }
    let list = selected.get(..count).unwrap_or(&[]);
    for (x, shade) in shades.iter_mut().enumerate() {
        // Best candidate: smallest X wins, ties keep the lowest OAM index.
        let mut best: Option<(i16, u8, u8)> = None;
        for &index in list {
            let Some(entry) = oam.get(index * 4..index * 4 + 4) else {
                continue;
            };
            let sx = i16::from(entry.get(1).copied().unwrap_or(0)) - 8;
            let col = x as i16 - sx;
            if !(0..8).contains(&col) || best.is_some_and(|(bx, _, _)| bx <= sx) {
                continue;
            }
            let top = i16::from(entry.first().copied().unwrap_or(0)) - 16;
            let color = sprite_pixel(vram, entry, tall, col as u8, (i16::from(ly) - top) as u8);
            if color != 0 {
                best = Some((sx, entry.get(3).copied().unwrap_or(0), color));
            }
        }
        if let Some((_, flags, color)) = best {
            let behind = flags & FLAG_BG_PRIORITY != 0 && bg.get(x).copied().unwrap_or(0) != 0;
            if !behind {
                let pal = if flags & FLAG_PALETTE != 0 {
                    regs.obp1
                } else {
                    regs.obp0
                };
                *shade = map_color(pal, color);
            }
        }
    }
}
