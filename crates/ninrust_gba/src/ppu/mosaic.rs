//! BG dispatch with mosaic support.
//!
//! Vertical mosaic renders the snapped source line; for affine/bitmap layers the
//! reference point is rewound by `PB`/`PD` per skipped line (the hardware latches
//! the reference of the first line of each mosaic block, which is equivalent).

use super::Ppu;
use super::line::WIDTH;

/// Kind of background renderer.
#[derive(Clone, Copy)]
pub(super) enum BgKind {
    Text,
    Affine(usize),
    Bitmap(u16),
}

impl Ppu {
    /// Renders BG `bg` of `kind` for line `y`, applying BGxCNT mosaic.
    pub(super) fn render_bg(&mut self, bg: usize, kind: BgKind, y: usize) {
        let mos = self.bgcnt(bg) & 0x40 != 0;
        let m = self.mosaic();
        let (mh, mv) = (usize::from(m & 15) + 1, usize::from((m >> 4) & 15) + 1);
        let skip = if mos { y % mv } else { 0 };
        match kind {
            BgKind::Text => self.render_text(bg, y - skip),
            BgKind::Affine(a) => self.with_rewound_ref(a, skip, |p| p.render_affine(a, y)),
            BgKind::Bitmap(mode) => self.with_rewound_ref(0, skip, |p| p.render_bitmap(mode, y)),
        }
        if mos && mh > 1 {
            let px = &mut self.layers[bg].px;
            for x in 0..WIDTH {
                px[x] = px[x - x % mh];
            }
        }
    }

    fn with_rewound_ref(&mut self, a: usize, lines: usize, f: impl FnOnce(&mut Self)) {
        let (rx, ry) = (self.ref_x[a], self.ref_y[a]);
        let n = lines as i32;
        self.ref_x[a] = rx.wrapping_sub(i32::from(self.affine_param(a, 1)).wrapping_mul(n));
        self.ref_y[a] = ry.wrapping_sub(i32::from(self.affine_param(a, 3)).wrapping_mul(n));
        f(self);
        self.ref_x[a] = rx;
        self.ref_y[a] = ry;
    }
}
