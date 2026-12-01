//! Mosaic helpers: block-aligned line selection and horizontal replication.

use crate::ppu::PpuRegs;
use crate::ppu::layers::LayerPixel;

/// Line whose content is shown on `line` (1-based) when mosaic is active.
pub(super) fn effective_line(regs: &PpuRegs, line: u32, enabled: bool) -> u32 {
    let size = u32::from(regs.mosaic_size());
    if enabled && size > 1 {
        let first = line.saturating_sub(1);
        1 + (first / size) * size
    } else {
        line
    }
}

/// Replicates the first pixel of every mosaic block across the block.
pub(super) fn apply_horizontal(regs: &PpuRegs, layer: &mut [LayerPixel], width: usize) {
    let size = usize::from(regs.mosaic_size()) * (width / 256);
    if size <= 1 {
        return;
    }
    for x in 0..width {
        layer[x] = layer[x - x % size];
    }
}
