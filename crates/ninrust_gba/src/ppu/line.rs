//! Per-line layer buffers and composition.

use super::Ppu;
use super::blend;
use super::color::bgr555_to_rgba;
use super::mosaic::BgKind;
use super::window::ALL_VISIBLE;

/// Screen width in pixels.
pub const WIDTH: usize = 240;
/// Screen height in pixels.
pub const HEIGHT: usize = 160;
/// Flag set in a layer entry when the pixel is opaque.
pub const OPAQUE: u16 = 0x8000;

/// One BG layer line: BGR555 color plus [`OPAQUE`], transparent when 0.
#[derive(Clone, Debug)]
pub struct LayerLine {
    /// Pixel entries.
    pub px: [u16; WIDTH],
    /// Priority (0 = front).
    pub priority: u8,
    /// Layer rendered for this line.
    pub enabled: bool,
}

impl Default for LayerLine {
    fn default() -> Self {
        Self {
            px: [0; WIDTH],
            priority: 0,
            enabled: false,
        }
    }
}

impl Ppu {
    /// Renders one visible line into the frame buffer.
    pub(super) fn render_line(&mut self, y: usize) {
        let dispcnt = self.dispcnt();
        if dispcnt & 0x80 != 0 {
            for x in 0..WIDTH {
                self.frame.set_pixel(x as u32, y as u32, [255; 4]);
            }
        } else {
            for l in &mut self.layers {
                *l = LayerLine::default();
            }
            let mode = dispcnt & 7;
            for bg in 0..4 {
                if dispcnt & (0x100 << bg) == 0 {
                    continue;
                }
                let kind = match (mode, bg) {
                    (0, _) | (1, 0 | 1) => BgKind::Text,
                    (1, 2) => BgKind::Affine(0),
                    (2, 2 | 3) => BgKind::Affine(bg - 2),
                    (3..=5, 2) => BgKind::Bitmap(mode),
                    _ => continue,
                };
                self.render_bg(bg, kind, y);
            }
            self.render_obj(y);
            self.compose(y);
        }
        for b in 0..2 {
            self.ref_x[b] = self.ref_x[b].wrapping_add(i32::from(self.affine_param(b, 1)));
            self.ref_y[b] = self.ref_y[b].wrapping_add(i32::from(self.affine_param(b, 3)));
        }
    }

    /// Combines BG, OBJ and backdrop of line `y` honoring windows and effects.
    pub(super) fn compose(&mut self, y: usize) {
        let backdrop = u16::from_le_bytes([self.pal[0], self.pal[1]]) & 0x7FFF;
        let (vhit, windowed) = self.window_line_state(y);
        let dispcnt = self.dispcnt();
        let bld = self.bldcnt();
        let mode = (bld >> 6) & 3;
        let eva = u32::from(self.bldalpha() & 31).min(16);
        let evb = u32::from((self.bldalpha() >> 8) & 31).min(16);
        let evy = u32::from(self.bldy() & 31).min(16);
        for x in 0..WIDTH {
            let mask = if windowed {
                self.window_mask(x, vhit)
            } else {
                ALL_VISIBLE
            };
            // (key, kind, color); lower key wins. OBJ beats BGs of equal priority.
            let mut top = (u32::MAX, 5usize, backdrop);
            let mut second = (u32::MAX, 5usize, backdrop);
            let mut offer = |key: u32, kind: usize, c: u16| {
                if key < top.0 {
                    second = top;
                    top = (key, kind, c);
                } else if key < second.0 {
                    second = (key, kind, c);
                }
            };
            for (i, l) in self.layers.iter().enumerate() {
                if l.enabled && mask & (1 << i) != 0 && l.px[x] & OPAQUE != 0 {
                    offer(
                        u32::from(l.priority) * 8 + 1 + i as u32,
                        i,
                        l.px[x] & 0x7FFF,
                    );
                }
            }
            if dispcnt & 0x1000 != 0 && mask & 0x10 != 0 && self.obj.px[x] & OPAQUE != 0 {
                offer(u32::from(self.obj.prio[x]) * 8, 4, self.obj.px[x] & 0x7FFF);
            }
            let (_, tk, tc) = top;
            let (_, sk, sc) = if second.0 == u32::MAX {
                (0, 5, backdrop)
            } else {
                second
            };
            let is_first = bld & (1 << tk) != 0;
            let is_second = bld & (0x100 << sk) != 0;
            let mut c = tc;
            if mask & 0x20 != 0 {
                let semi = tk == 4 && self.obj.semi[x];
                if semi && is_second {
                    c = blend::alpha(tc, sc, eva, evb);
                } else if is_first {
                    c = match mode {
                        1 if is_second => blend::alpha(tc, sc, eva, evb),
                        2 => blend::brighten(tc, evy),
                        3 => blend::darken(tc, evy),
                        _ => tc,
                    };
                }
            }
            self.frame.set_pixel(x as u32, y as u32, bgr555_to_rgba(c));
        }
    }

    pub(super) fn pal_color(&self, index: usize) -> u16 {
        let i = (index * 2) & 0x3FE;
        u16::from_le_bytes([self.pal[i], self.pal[i + 1]]) & 0x7FFF
    }
}
