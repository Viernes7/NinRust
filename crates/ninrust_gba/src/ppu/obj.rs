//! Sprites (OBJ): OAM parsing and the per-line OBJ buffer.
//!
//! Simplification: sprite line N is rendered together with BG line N (the
//! hardware evaluates it one line early and has a per-line cycle budget,
//! neither is modelled).

use super::Ppu;
use super::line::{OPAQUE, WIDTH};

/// Sprite sizes by shape (square, wide, tall) and size field.
const SIZES: [[(i32, i32); 4]; 3] = [
    [(8, 8), (16, 16), (32, 32), (64, 64)],
    [(16, 8), (32, 8), (32, 16), (64, 32)],
    [(8, 16), (8, 32), (16, 32), (32, 64)],
];

/// The composed OBJ layer for one line.
#[derive(Clone, Debug)]
pub struct ObjLine {
    /// BGR555 color plus [`OPAQUE`], 0 when empty.
    pub px: [u16; WIDTH],
    /// Priority of the sprite that owns the pixel.
    pub prio: [u8; WIDTH],
    /// Pixel comes from a semi-transparent sprite.
    pub semi: [bool; WIDTH],
    /// Pixel is covered by an OBJ-window sprite.
    pub win: [bool; WIDTH],
}

impl Default for ObjLine {
    fn default() -> Self {
        Self {
            px: [0; WIDTH],
            prio: [4; WIDTH],
            semi: [false; WIDTH],
            win: [false; WIDTH],
        }
    }
}

/// Decoded OAM entry geometry.
pub(super) struct Sprite {
    pub a2: u16,
    pub w: i32,
    pub h: i32,
    pub affine: bool,
    pub hflip: bool,
    pub vflip: bool,
    pub color256: bool,
    /// Affine parameters PA PB PC PD.
    pub params: [i32; 4],
}

impl Ppu {
    /// Renders all sprites that touch line `y` into the OBJ buffer.
    pub(super) fn render_obj(&mut self, y: usize) {
        let mut line = ObjLine::default();
        let d = self.dispcnt();
        if d & 0x1000 != 0 {
            let mos = self.mosaic();
            let mh = i32::from((mos >> 8) & 15) + 1;
            let mv = y as i32 % (i32::from((mos >> 12) & 15) + 1);
            for i in 0..128u32 {
                self.draw_sprite(&mut line, i, y as i32, mh, mv);
            }
        }
        self.obj = line;
    }

    fn draw_sprite(&self, line: &mut ObjLine, i: u32, y: i32, mh: i32, mv: i32) {
        let a0 = self.oam_read16(i * 8);
        let a1 = self.oam_read16(i * 8 + 2);
        let a2 = self.oam_read16(i * 8 + 4);
        let affine = a0 & 0x100 != 0;
        let bit9 = a0 & 0x200 != 0;
        let mode = (a0 >> 10) & 3;
        let shape = usize::from(a0 >> 14);
        if (!affine && bit9) || mode == 3 || shape == 3 {
            return;
        }
        let (w, h) = SIZES[shape][usize::from(a1 >> 14)];
        let (bw, bh) = if affine && bit9 {
            (w * 2, h * 2)
        } else {
            (w, h)
        };
        let dy = (y - i32::from(a0 & 255)) & 255;
        if dy >= bh {
            return;
        }
        let mosaic = a0 & 0x1000 != 0;
        let dy_e = if mosaic { (dy - mv).max(0) } else { dy };
        let x0 = i32::from(((a1 & 0x1FF) << 7) as i16 >> 7);
        let mut params = [0; 4];
        if affine {
            let g = u32::from((a1 >> 9) & 31) * 32;
            for (n, p) in params.iter_mut().enumerate() {
                *p = i32::from(self.oam_read16(g + 6 + n as u32 * 8) as i16);
            }
        }
        let s = Sprite {
            a2,
            w,
            h,
            affine,
            hflip: !affine && a1 & 0x1000 != 0,
            vflip: !affine && a1 & 0x2000 != 0,
            color256: a0 & 0x2000 != 0,
            params,
        };
        for sx in 0..bw {
            let x = x0 + sx;
            if !(0..WIDTH as i32).contains(&x) {
                continue;
            }
            let sx_e = if mosaic { (x - x % mh - x0).max(0) } else { sx };
            let Some(color) = self.sprite_texel(&s, sx_e, dy_e, bw, bh) else {
                continue;
            };
            let x = x as usize;
            if mode == 2 {
                line.win[x] = true;
                continue;
            }
            let prio = ((a2 >> 10) & 3) as u8;
            if line.px[x] & OPAQUE == 0 || prio < line.prio[x] {
                line.px[x] = color | OPAQUE;
                line.prio[x] = prio;
                line.semi[x] = mode == 1;
            }
        }
    }
}
