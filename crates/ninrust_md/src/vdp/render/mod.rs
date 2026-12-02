//! VDP scanline renderer: planes A/B, window, sprites and priority composition.
//!
//! Layer buffers hold one byte per pixel: 0 is transparent, otherwise
//! `0x80 | priority << 6 | cram_index` (palette * 16 + colour, 0..=63).

mod compose;
mod planes;
mod sprites;
mod window;

#[cfg(test)]
mod tests_planes;
#[cfg(test)]
mod tests_sprites;
#[cfg(test)]
mod tests_util;
#[cfg(test)]
mod tests_window;

use super::color::{Shade, cram_to_rgb};
use super::{VdpMemory, VdpRegs};

/// One layer line: 0 = transparent, else `0x80 | priority << 6 | cram_index`.
pub(super) type LayerLine = [u8; 320];

/// Per-line status produced by the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineFlags {
    /// More sprites (or sprite pixels) than the line limit.
    pub sprite_overflow: bool,
    /// Two opaque sprite pixels overlapped.
    pub sprite_collision: bool,
}

/// Renders one active line into `out` as 0x00RRGGBB pixels.
///
/// In H40 mode `out[0..320]` is written; in H32 mode only `out[0..256]`.
/// Interlace mode 2 draws the even field (`line * 2`) as the field number is
/// not part of the renderer inputs.
pub fn render_line(regs: &VdpRegs, mem: &VdpMemory, line: u16, out: &mut [u32; 320]) -> LineFlags {
    let width = regs.screen_width() as usize;
    let backdrop = cram_to_rgb(
        mem.cram.get(regs.background_index()).copied().unwrap_or(0),
        Shade::Normal,
    );
    if !regs.display_enabled() {
        out[..width].fill(backdrop);
        return LineFlags::default();
    }
    let mut a = [0u8; 320];
    let mut b = [0u8; 320];
    let mut s = [0u8; 320];
    planes::render_plane(regs, mem, line, false, &mut a);
    planes::render_plane(regs, mem, line, true, &mut b);
    window::overlay_window(regs, mem, line, &mut a);
    let flags = sprites::render_sprites(regs, mem, line, &mut s);
    compose::compose(regs, mem, [&a, &b, &s], out);
    if regs.left_column_blank() {
        out[..8].fill(backdrop);
    }
    flags
}
