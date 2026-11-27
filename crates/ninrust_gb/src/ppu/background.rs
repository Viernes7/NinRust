//! Background and window scanline rendering (colour indices 0-3).

use super::registers::{
    LCDC_BG_ENABLE, LCDC_BG_MAP, LCDC_TILE_DATA, LCDC_WINDOW_ENABLE, LCDC_WINDOW_MAP, Registers,
};
use crate::ppu::SCREEN_WIDTH;

const WIDTH: usize = SCREEN_WIDTH as usize;

/// Returns `true` when the window is drawn on the current line.
pub(super) fn window_visible(regs: &Registers, wy_latched: bool) -> bool {
    regs.has(LCDC_WINDOW_ENABLE | LCDC_BG_ENABLE) && wy_latched && regs.wx <= 166
}

/// Decodes one pixel of the tile referenced by `map_base` at map pixel `(px, py)`.
fn tile_pixel(vram: &[u8], regs: &Registers, map_base: usize, px: u8, py: u8) -> u8 {
    let map_index = map_base + usize::from(py / 8) * 32 + usize::from(px / 8);
    let tile = vram.get(map_index).copied().unwrap_or(0);
    let base = if regs.has(LCDC_TILE_DATA) {
        usize::from(tile) * 16
    } else {
        0x1000usize.wrapping_add_signed(isize::from(tile as i8) * 16)
    };
    let row = base + usize::from(py % 8) * 2;
    let lo = vram.get(row).copied().unwrap_or(0);
    let hi = vram.get(row + 1).copied().unwrap_or(0);
    let bit = 7 - (px % 8);
    (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
}

/// Renders colour indices of the BG (and window when `window_line` is set)
/// for scanline `ly` into `out`.
pub(super) fn render_line(
    vram: &[u8],
    regs: &Registers,
    ly: u8,
    window_line: Option<u8>,
    out: &mut [u8; WIDTH],
) {
    let bg_map = if regs.has(LCDC_BG_MAP) {
        0x1C00
    } else {
        0x1800
    };
    let win_map = if regs.has(LCDC_WINDOW_MAP) {
        0x1C00
    } else {
        0x1800
    };
    let win_start = i16::from(regs.wx) - 7;
    let bg_y = ly.wrapping_add(regs.scy);
    for (x, slot) in out.iter_mut().enumerate() {
        let sx = x as i16;
        *slot = match window_line {
            Some(line) if sx >= win_start => {
                let wx = (sx - win_start) as u8;
                tile_pixel(vram, regs, win_map, wx, line)
            }
            _ => tile_pixel(vram, regs, bg_map, (x as u8).wrapping_add(regs.scx), bg_y),
        };
    }
}
