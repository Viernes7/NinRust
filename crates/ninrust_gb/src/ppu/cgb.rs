//! Game Boy Color scanline renderer: map attributes, VRAM bank 1 tiles and
//! RGB555 palettes. Pixels are stored as RGB555 values in `Ppu::back_cgb`.

use super::Ppu;
use super::registers::{
    LCDC_BG_ENABLE, LCDC_BG_MAP, LCDC_OBJ_ENABLE, LCDC_OBJ_TALL, LCDC_TILE_DATA,
    LCDC_WINDOW_ENABLE, LCDC_WINDOW_MAP, Registers,
};
use crate::ppu::SCREEN_WIDTH;

const WIDTH: usize = SCREEN_WIDTH as usize;
const BANK_SIZE: usize = 0x2000;
const MAX_PER_LINE: usize = 10;
const ATTR_BANK: u8 = 0x08;
const ATTR_X_FLIP: u8 = 0x20;
const ATTR_Y_FLIP: u8 = 0x40;
const ATTR_PRIORITY: u8 = 0x80;

/// RGB555 colour `color` (0-3) of palette `palette` (0-7) in palette RAM.
fn palette_color(ram: &[u8], palette: u8, color: u8) -> u16 {
    let at = usize::from(palette & 7) * 8 + usize::from(color & 3) * 2;
    let lo = ram.get(at).copied().unwrap_or(0xFF);
    let hi = ram.get(at + 1).copied().unwrap_or(0xFF);
    u16::from_le_bytes([lo, hi]) & 0x7FFF
}

/// Colour index of row `row`, column `bit` (7 = leftmost) of a tile.
fn tile_color(data: &[u8], tile_addr: usize, row: u8, bit: u8) -> u8 {
    let at = tile_addr + usize::from(row) * 2;
    let lo = data.get(at).copied().unwrap_or(0);
    let hi = data.get(at + 1).copied().unwrap_or(0);
    (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
}

/// Colour index and map attributes of the BG/window pixel `(px, py)`.
fn bg_pixel(banks: [&[u8]; 2], regs: &Registers, map: usize, px: u8, py: u8) -> (u8, u8) {
    let at = map + usize::from(py / 8) * 32 + usize::from(px / 8);
    let tile = banks[0].get(at).copied().unwrap_or(0);
    let attr = banks[1].get(at).copied().unwrap_or(0);
    let addr = if regs.has(LCDC_TILE_DATA) {
        usize::from(tile) * 16
    } else {
        0x1000usize.wrapping_add_signed(isize::from(tile as i8) * 16)
    };
    let row = if attr & ATTR_Y_FLIP != 0 {
        7 - py % 8
    } else {
        py % 8
    };
    let bit = if attr & ATTR_X_FLIP != 0 {
        px % 8
    } else {
        7 - px % 8
    };
    let data = banks[usize::from(attr & ATTR_BANK != 0)];
    (tile_color(data, addr, row, bit), attr)
}

/// BG and window colour indices plus their attributes for line `ly`.
fn render_bg(
    banks: [&[u8]; 2],
    regs: &Registers,
    ly: u8,
    window_line: Option<u8>,
    idx: &mut [u8; WIDTH],
    attr: &mut [u8; WIDTH],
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
    for (x, (i, a)) in idx.iter_mut().zip(attr.iter_mut()).enumerate() {
        let sx = x as i16;
        (*i, *a) = match window_line {
            Some(line) if sx >= win_start => {
                bg_pixel(banks, regs, win_map, (sx - win_start) as u8, line)
            }
            _ => bg_pixel(banks, regs, bg_map, (x as u8).wrapping_add(regs.scx), bg_y),
        };
    }
}

/// Sprite colour index at `(col, row)` of an OAM entry.
fn sprite_color(banks: [&[u8]; 2], entry: &[u8], tall: bool, col: u8, row: u8) -> u8 {
    let height: u8 = if tall { 16 } else { 8 };
    let flags = entry.get(3).copied().unwrap_or(0);
    let row = if flags & ATTR_Y_FLIP != 0 {
        height - 1 - row
    } else {
        row
    };
    let bit = if flags & ATTR_X_FLIP != 0 {
        col
    } else {
        7 - col
    };
    let mut tile = entry.get(2).copied().unwrap_or(0);
    if tall {
        tile = (tile & 0xFE) | (row / 8);
    }
    let data = banks[usize::from(flags & ATTR_BANK != 0)];
    tile_color(data, usize::from(tile) * 16, row % 8, bit)
}

/// Draws the sprites of line `ly` over `out`; the lowest OAM index wins.
fn render_sprites(
    oam: &[u8],
    banks: [&[u8]; 2],
    regs: &Registers,
    ly: u8,
    bg: (&[u8; WIDTH], &[u8; WIDTH]),
    obj_ram: &[u8],
    out: &mut [u16; WIDTH],
) {
    let tall = regs.has(LCDC_OBJ_TALL);
    let height: i16 = if tall { 16 } else { 8 };
    let line = i16::from(ly);
    let mut list = [0usize; MAX_PER_LINE];
    let mut count = 0;
    for (index, entry) in oam.chunks_exact(4).enumerate() {
        let top = i16::from(entry.first().copied().unwrap_or(0)) - 16;
        if line >= top && line < top + height {
            match list.get_mut(count) {
                Some(slot) => *slot = index,
                None => break,
            }
            count += 1;
        }
    }
    let master = regs.has(LCDC_BG_ENABLE);
    for (x, pixel) in out.iter_mut().enumerate() {
        for &index in list.get(..count).unwrap_or(&[]) {
            let Some(entry) = oam.get(index * 4..index * 4 + 4) else {
                continue;
            };
            let sx = i16::from(entry.get(1).copied().unwrap_or(0)) - 8;
            let col = x as i16 - sx;
            if !(0..8).contains(&col) {
                continue;
            }
            let top = i16::from(entry.first().copied().unwrap_or(0)) - 16;
            let color = sprite_color(banks, entry, tall, col as u8, (line - top) as u8);
            if color == 0 {
                continue;
            }
            let flags = entry.get(3).copied().unwrap_or(0);
            let bg_wins = master
                && bg.0.get(x).copied().unwrap_or(0) != 0
                && (bg.1.get(x).copied().unwrap_or(0) | flags) & ATTR_PRIORITY != 0;
            if !bg_wins {
                *pixel = palette_color(obj_ram, flags & 7, color);
            }
            break;
        }
    }
}

impl Ppu {
    /// Renders line `self.ly` in CGB mode into `back_cgb`.
    pub(super) fn render_line_cgb(&mut self) {
        let ly = self.ly;
        if ly == self.regs.wy {
            self.wy_latched = true;
        }
        let (bank0, bank1) = self.vram.split_at(BANK_SIZE);
        let banks = [bank0, bank1];
        let window = self.wy_latched && self.regs.has(LCDC_WINDOW_ENABLE) && self.regs.wx <= 166;
        let mut idx = [0u8; WIDTH];
        let mut attr = [0u8; WIDTH];
        let line = window.then_some(self.window_line);
        render_bg(banks, &self.regs, ly, line, &mut idx, &mut attr);
        let mut out = [0u16; WIDTH];
        for ((px, &i), &a) in out.iter_mut().zip(&idx).zip(&attr) {
            *px = palette_color(&self.bg_pal, a, i);
        }
        if self.regs.has(LCDC_OBJ_ENABLE) {
            let bg = (&idx, &attr);
            let oam = &self.oam;
            render_sprites(oam, banks, &self.regs, ly, bg, &self.obj_pal, &mut out);
        }
        if window {
            self.window_line = self.window_line.wrapping_add(1);
        }
        let start = usize::from(ly) * WIDTH;
        if let Some(dst) = self.back_cgb.get_mut(start..start + WIDTH) {
            dst.copy_from_slice(&out);
        }
    }
}
