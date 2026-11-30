//! Shared helpers for renderer tests.

use crate::vdp::color::{Shade, cram_to_rgb};
use crate::vdp::{VdpMemory, VdpRegs};

pub const PLANE_A: usize = 0x2000;
pub const PLANE_B: usize = 0x4000;
pub const WINDOW: usize = 0x6000;
pub const SPRITES: usize = 0x8000;
pub const HSCROLL: usize = 0xA000;

/// H40, display on, plane A/B/window/sprite/hscroll tables at the constants above.
pub fn setup() -> (VdpRegs, VdpMemory) {
    let mut r = VdpRegs::default();
    r.0[1] = 0x40;
    r.0[2] = (PLANE_A >> 10) as u8;
    r.0[3] = (WINDOW >> 10) as u8;
    r.0[4] = (PLANE_B >> 13) as u8;
    r.0[5] = (SPRITES >> 9) as u8;
    r.0[12] = 0x81;
    r.0[13] = (HSCROLL >> 10) as u8;
    let mut m = VdpMemory::default();
    for i in 0..64 {
        // Distinct colours: channel levels derived from the index.
        m.cram[i] = (((i as u16 * 3) & 7) << 1)
            | (((i as u16 * 5 + 1) & 7) << 5)
            | (((i as u16 * 7 + 2) & 7) << 9);
    }
    (r, m)
}

/// Fills tile `n` with colour `col` (all pixels), except column 0 left as `col`.
pub fn fill_tile(m: &mut VdpMemory, n: usize, col: u8) {
    for i in 0..32 {
        m.vram[n * 32 + i] = col << 4 | col;
    }
}

/// Tile whose rows are colour `row + 1`.
pub fn row_tile(m: &mut VdpMemory, n: usize) {
    for row in 0..8 {
        for i in 0..4 {
            let c = row as u8 + 1;
            m.vram[n * 32 + row * 4 + i] = c << 4 | c;
        }
    }
}

/// Tile whose pixel columns hold colours 1..=8 (column 0 is colour 1).
pub fn col_tile(m: &mut VdpMemory, n: usize) {
    for row in 0..8 {
        for i in 0..4 {
            m.vram[n * 32 + row * 4 + i] = ((2 * i + 1) as u8) << 4 | (2 * i + 2) as u8;
        }
    }
}

pub fn put_name(m: &mut VdpMemory, base: usize, width: usize, cx: usize, cy: usize, entry: u16) {
    m.write_vram_word((base + (cy * width + cx) * 2) as u16, entry);
}

pub fn rgb(m: &VdpMemory, idx: usize) -> u32 {
    cram_to_rgb(m.cram[idx], Shade::Normal)
}

pub fn render(r: &VdpRegs, m: &VdpMemory, line: u16) -> [u32; 320] {
    let mut out = [0xDEAD_BEEF; 320];
    super::render_line(r, m, line, &mut out);
    out
}

/// Writes a sprite entry (Y, size byte, link, attributes, X).
pub fn put_sprite(m: &mut VdpMemory, n: usize, y: u16, size: u16, link: u16, attr: u16, x: u16) {
    let a = (SPRITES + n * 8) as u16;
    m.write_vram_word(a, y);
    m.write_vram_word(a + 2, size << 8 | link);
    m.write_vram_word(a + 4, attr);
    m.write_vram_word(a + 6, x);
}
