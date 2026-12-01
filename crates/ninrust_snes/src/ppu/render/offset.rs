//! Offset-per-tile lookup (modes 2, 4 and 6): BG3 supplies scroll overrides.

use super::bg::map_entry;
use crate::ppu::{PpuMemory, PpuRegs};

/// Scroll `(h, v)` for output tile column `k >= 1` of background `bg` (0 or 1).
///
/// The first visible column keeps the normal scroll. The horizontal override
/// replaces the scroll bits above bit 2; the vertical one replaces it all.
pub(super) fn lookup(
    regs: &PpuRegs,
    mem: &PpuMemory,
    bg: usize,
    k: usize,
    hofs: u32,
    vofs: u32,
) -> (u32, u32) {
    let col = (u32::from(regs.hofs(2)) >> 3) + (k as u32 - 1);
    let row = u32::from(regs.bg_vofs[2]) >> 3;
    let base = regs.bg_map_base(2);
    let size = regs.bg_map_size(2);
    let first = map_entry(&mem.vram, base, size, col, row);
    let (h_entry, v_entry) = if regs.mode() == 4 {
        if first & 0x8000 == 0 {
            (first, 0)
        } else {
            (0, first)
        }
    } else {
        (first, map_entry(&mem.vram, base, size, col, row + 1))
    };
    let mask = 0x2000u16 << bg;
    let h = if h_entry & mask != 0 {
        (hofs & 7) | u32::from(h_entry & 0x3F8)
    } else {
        hofs
    };
    let v = if v_entry & mask != 0 {
        u32::from(v_entry & 0x3FF)
    } else {
        vofs
    };
    (h, v)
}
