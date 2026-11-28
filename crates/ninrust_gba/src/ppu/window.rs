//! Window masks (WIN0, WIN1, OBJ window, outside).

use super::Ppu;

/// Layer-enable byte used when no window is active: all layers and effects.
pub(super) const ALL_VISIBLE: u8 = 0x3F;

/// `true` if `pos` lies in the range `lo..hi` with the GBA wrap rule; `hi` is clamped to `limit`.
fn in_range(pos: u32, lo: u32, hi: u32, limit: u32) -> bool {
    let hi = if hi > limit { limit } else { hi };
    if lo > hi {
        pos >= lo || pos < hi
    } else {
        pos >= lo && pos < hi
    }
}

impl Ppu {
    /// Per-line window state: (WIN0 vertical hit, WIN1 vertical hit, any window enabled).
    pub(super) fn window_line_state(&self, y: usize) -> ([bool; 2], bool) {
        let d = self.dispcnt();
        let mut v = [false; 2];
        for (w, hit) in v.iter_mut().enumerate() {
            let r = u32::from(self.win_range(2 + w));
            *hit = d & (0x2000 << w) != 0 && in_range(y as u32, r >> 8, r & 255, 160);
        }
        (v, d & 0xE000 != 0)
    }

    /// Layer/effect enable byte for pixel `x`.
    pub(super) fn window_mask(&self, x: usize, vhit: [bool; 2]) -> u8 {
        for (w, &vh) in vhit.iter().enumerate() {
            let r = u32::from(self.win_range(w));
            if vh && in_range(x as u32, r >> 8, r & 255, 240) {
                return (self.winin() >> (8 * w)) as u8 & 0x3F;
            }
        }
        if self.dispcnt() & 0x8000 != 0 && self.obj.win[x] {
            return (self.winout() >> 8) as u8 & 0x3F;
        }
        self.winout() as u8 & 0x3F
    }
}
