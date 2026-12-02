//! Window plane: replaces plane A inside its zone, without scrolling.

use super::LayerLine;
use super::planes::entry_pixel;
use crate::vdp::{VdpMemory, VdpRegs};

/// Overlays the window onto the plane A line.
pub(super) fn overlay_window(regs: &VdpRegs, mem: &VdpMemory, line: u16, a: &mut LayerLine) {
    let (hx, right) = regs.window_h();
    let (vy, bottom) = regs.window_v();
    // The vertical split is counted in cells of 8 scanlines. In interlace mode 2
    // a cell is 16 output lines tall (`y = line * 2`), which is still 8 scanlines,
    // so `line / 8` equals `y / 16` and no mode-specific scaling is needed.
    let cell_line = u32::from(line) / 8;
    let v_in = if bottom {
        cell_line >= vy
    } else {
        cell_line < vy
    };
    let il2 = regs.interlace_mode() == 3;
    let cell_h: u32 = if il2 { 16 } else { 8 };
    let y = if il2 {
        u32::from(line) * 2
    } else {
        u32::from(line)
    };
    let w_cells: u32 = if regs.h40() { 64 } else { 32 };
    let nt = u32::from(regs.window_addr());
    let width = regs.screen_width() as usize;
    for (x, slot) in a.iter_mut().enumerate().take(width) {
        let cell_x = x as u32 / 8;
        let h_in = if right { cell_x >= hx } else { cell_x < hx };
        if !(v_in || h_in) {
            continue;
        }
        let cell = (y / cell_h) * w_cells + cell_x;
        let entry = mem.read_vram_word(((nt + cell * 2) & 0xFFFF) as u16);
        *slot = entry_pixel(mem, entry, x as u32 % 8, y % cell_h, il2);
    }
}
