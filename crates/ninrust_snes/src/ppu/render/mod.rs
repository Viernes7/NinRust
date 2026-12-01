//! Background, mode 7 and sprite rendering into `LineLayers` (F9.8).
//!
//! Layers disabled by `TM`/`TS` are still drawn; the compositor masks them.
//! Line convention: line `L` (1-based) shows scrolled row `L + vofs`.
//! Approximations: in modes 5/6 interlace is ignored; offset-per-tile columns
//! follow 16 output pixels per tile; mode 7 mosaic selects its source line
//! from BG1 or BG2 (EXTBG) flags.

mod bg;
mod mode7;
mod mosaic;
mod offset;
mod sprites;
#[cfg(test)]
mod tests_bg;
#[cfg(test)]
mod tests_mode7;
#[cfg(test)]
mod tests_sprites;
mod tiles;

use super::layers::LineLayers;
use super::{PpuMemory, PpuRegs};

/// Bits per pixel of BG1-BG4 for each mode (0 = layer absent).
fn bpp_table(mode: u8) -> [u8; 4] {
    match mode {
        0 => [2, 2, 2, 2],
        1 => [4, 4, 2, 0],
        2 => [4, 4, 0, 0],
        3 => [8, 4, 0, 0],
        4 => [8, 2, 0, 0],
        5 => [4, 2, 0, 0],
        6 => [4, 0, 0, 0],
        _ => [0; 4],
    }
}

/// Fills `out` with the layers of `line` (1..=224).
pub fn render_layers(regs: &PpuRegs, mem: &PpuMemory, line: u16, out: &mut LineLayers) {
    out.clear();
    let line = u32::from(line);
    let mode = regs.mode();
    out.hires = regs.hires_mode();
    let width = if out.hires { 512 } else { 256 };
    if mode == 7 {
        let any = regs.bg_mosaic(0) || (regs.extbg() && regs.bg_mosaic(1));
        let eff = mosaic::effective_line(regs, line, any);
        mode7::render_mode7(regs, mem, eff, &mut out.bg);
        for n in 0..2 {
            if regs.bg_mosaic(n) {
                mosaic::apply_horizontal(regs, &mut out.bg[n], 256);
            }
        }
    } else {
        for (n, &bpp) in bpp_table(mode).iter().enumerate() {
            if bpp == 0 {
                continue;
            }
            let eff = mosaic::effective_line(regs, line, regs.bg_mosaic(n));
            bg::render_bg(regs, mem, n, bpp, eff, &mut out.bg[n]);
            if regs.bg_mosaic(n) {
                mosaic::apply_horizontal(regs, &mut out.bg[n], width);
            }
        }
    }
    sprites::render_sprites(regs, mem, line, out);
}
