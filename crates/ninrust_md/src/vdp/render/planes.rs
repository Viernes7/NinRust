//! Scrolling planes A and B.

use super::LayerLine;
use crate::vdp::regs::HScrollMode;
use crate::vdp::{VdpMemory, VdpRegs};

/// Reads one 4-bit pattern pixel (no flips) and returns the colour nibble.
///
/// `row` is the line inside the cell (0..8, or 0..16 in interlace mode 2).
pub(super) fn pattern_nibble(mem: &VdpMemory, tile: u16, row: u32, px: u32, il2: bool) -> u8 {
    let size: u32 = if il2 { 64 } else { 32 };
    let addr = (u32::from(tile & 0x7FF) * size + row * 4 + px / 2) & 0xFFFF;
    let byte = mem.vram[addr as usize];
    if px & 1 == 0 { byte >> 4 } else { byte & 0xF }
}

/// Decodes a name table entry at a pixel position inside its cell.
pub(super) fn entry_pixel(mem: &VdpMemory, entry: u16, px: u32, row: u32, il2: bool) -> u8 {
    let cell_h = if il2 { 16 } else { 8 };
    let row = if entry & 0x1000 != 0 {
        cell_h - 1 - row
    } else {
        row
    };
    let px = if entry & 0x0800 != 0 { 7 - px } else { px };
    let nib = pattern_nibble(mem, entry & 0x7FF, row, px, il2);
    if nib == 0 {
        return 0;
    }
    let pal = ((entry >> 13) & 3) as u8;
    let prio = ((entry >> 15) & 1) as u8;
    0x80 | prio << 6 | pal << 4 | nib
}

fn hscroll(regs: &VdpRegs, mem: &VdpMemory, line: u16, is_b: bool) -> i32 {
    let base = u32::from(regs.hscroll_table_addr());
    let off = match regs.hscroll_mode() {
        HScrollMode::Screen => 0,
        HScrollMode::Cell => u32::from(line & !7) * 4,
        HScrollMode::Line => u32::from(line) * 4,
    };
    let addr = (base + off + if is_b { 2 } else { 0 }) & 0xFFFF;
    i32::from(mem.read_vram_word(addr as u16) & 0x3FF)
}

/// Renders plane A (`is_b == false`) or plane B into `out`.
pub(super) fn render_plane(
    regs: &VdpRegs,
    mem: &VdpMemory,
    line: u16,
    is_b: bool,
    out: &mut LayerLine,
) {
    let il2 = regs.interlace_mode() == 3;
    let cell_h: u32 = if il2 { 16 } else { 8 };
    let y = if il2 {
        u32::from(line) * 2
    } else {
        u32::from(line)
    };
    let w_cells = regs.plane_width_cells();
    let h_px = regs.plane_height_cells() * cell_h;
    let w_px = (w_cells * 8) as i32;
    let nt = u32::from(if is_b {
        regs.plane_b_addr()
    } else {
        regs.plane_a_addr()
    });
    let hs = hscroll(regs, mem, line, is_b);
    let per_col = regs.vscroll_per_column();
    let vs_mask = if il2 { 0x7FF } else { 0x3FF };
    let width = regs.screen_width() as usize;
    for (x, slot) in out.iter_mut().enumerate().take(width) {
        let vs_idx = if per_col { (x / 16) * 2 } else { 0 } + usize::from(is_b);
        let vs = u32::from(mem.vsram.get(vs_idx).copied().unwrap_or(0)) & vs_mask;
        let ypos = (y + vs) % h_px;
        let xpos = (x as i32 - hs).rem_euclid(w_px) as u32;
        let cell = (ypos / cell_h) * w_cells + xpos / 8;
        let entry = mem.read_vram_word(((nt + cell * 2) & 0xFFFF) as u16);
        *slot = entry_pixel(mem, entry, xpos % 8, ypos % cell_h, il2);
    }
}
