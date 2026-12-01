//! DSP-1 command implementations (integer fixed point, own formulas).

use super::Dsp1;
use super::math::{cos16, isqrt, rot, sat16, sin16};
use super::table::Cmd;

/// Inverse of `coef * 2^exp`: returns the normalised mantissa (`0x4000..=0x7FFF` in
/// magnitude) and exponent such that `1/(coef*2^exp) = mant * 2^exp_out`.
pub fn inverse(coef: i16, exp: i16) -> (i16, i16) {
    if coef == 0 {
        return (0x7FFF, 0x002F);
    }
    let neg = coef < 0;
    let mut mag = (coef as i32).abs();
    let mut e = exp as i32;
    while mag < 0x4000 {
        mag <<= 1;
        e -= 1;
    }
    while mag > 0x7FFF {
        mag >>= 1;
        e += 1;
    }
    let mut m = (1i32 << 29) / mag;
    let mut e_out = -e - 29;
    if m > 0x7FFF {
        m >>= 1;
        e_out += 1;
    }
    let m = if neg { -m } else { m };
    (m as i16, e_out as i16)
}

impl Dsp1 {
    fn p(&self, i: usize) -> i64 {
        self.params[i] as i64
    }

    fn set_out(&mut self, words: &[i16]) {
        self.out = [0; 8];
        self.out[..words.len()].copy_from_slice(words);
    }

    /// Rotates `v` by the three angles (X, then Y, then Z axis), Q15 scaled by 1.0.
    fn rotate3(v: [i64; 3], zr: i32, yr: i32, xr: i32) -> [i64; 3] {
        let (y, z) = rot(xr, v[1], v[2]);
        let (x, z) = rot(yr, v[0], z);
        let (x, y) = rot(zr, x, y);
        [x, y, z]
    }

    fn mat_apply(&self, i: usize, v: [i64; 3], transpose: bool) -> [i16; 3] {
        let m = &self.mats[i];
        let mut out = [0i16; 3];
        for (r, o) in out.iter_mut().enumerate() {
            let mut acc = 0i64;
            for (c, vc) in v.iter().enumerate() {
                let idx = if transpose { c * 3 + r } else { r * 3 + c };
                acc += m[idx] as i64 * vc;
            }
            *o = sat16(acc >> 15);
        }
        out
    }

    /// Executes a command whose parameters are complete; fills the result buffer.
    pub(super) fn run(&mut self, cmd: Cmd) {
        let (p0, p1, p2) = (self.p(0), self.p(1), self.p(2));
        match cmd {
            Cmd::Multiply => self.set_out(&[sat16((p0 * p1) >> 15)]),
            Cmd::MultiplyPlus => self.set_out(&[sat16(((p0 * p1) >> 15) + 1)]),
            Cmd::Inverse => {
                let (m, e) = inverse(self.params[0], self.params[1]);
                self.set_out(&[m, e]);
            }
            Cmd::Triangle => {
                let a = self.params[0] as i32;
                let (s, c) = (sin16(a) as i64, cos16(a) as i64);
                self.set_out(&[sat16((p1 * s) >> 15), sat16((p1 * c) >> 15)]);
            }
            Cmd::Radius => {
                let sq = ((p0 * p0 + p1 * p1 + p2 * p2) << 1) as u32;
                self.set_out(&[sq as u16 as i16, (sq >> 16) as u16 as i16]);
            }
            Cmd::Range | Cmd::Range2 => {
                let r = self.p(3);
                let mut v = (p0 * p0 + p1 * p1 + p2 * p2 - r * r) >> 15;
                if cmd == Cmd::Range2 {
                    v += 1;
                }
                self.set_out(&[sat16(v)]);
            }
            Cmd::Distance => {
                let d = isqrt((p0 * p0 + p1 * p1 + p2 * p2) as u64);
                self.set_out(&[sat16(d as i64)]);
            }
            Cmd::Rotate => {
                let (x, y) = rot(self.params[0] as i32, p1, p2);
                self.set_out(&[sat16(x), sat16(y)]);
            }
            Cmd::Polar => {
                let (az, ay, ax) = (self.params[0] as i32, self.params[1] as i32, self.params[2]);
                let v = [self.p(3), self.p(4), self.p(5)];
                let (x, y) = rot(az, v[0], v[1]);
                let (x, z) = rot(ay, x, v[2]);
                let (y, z) = rot(ax as i32, y, z);
                self.set_out(&[sat16(x), sat16(y), sat16(z)]);
            }
            Cmd::Parameter => {
                let f = [p0, p1, p2];
                let (lfe, les) = (self.p(3), self.p(4));
                self.cam
                    .set(f, lfe, les, self.params[5] as i32, self.params[6] as i32);
                let (horizon, nadir) = self.cam.horizon();
                let c = self.cam.target(0, 0).unwrap_or((0, 0));
                self.set_out(&[horizon, nadir, sat16(c.0), sat16(c.1)]);
            }
            Cmd::Raster => {
                self.raster_vs = self.params[0];
                self.raster_out();
            }
            Cmd::Project => {
                let r = self.cam.project([p0, p1, p2]);
                self.set_out(&r);
            }
            Cmd::Target => {
                let (x, y) = self.cam.target(p0, p1).unwrap_or((0, 0));
                self.set_out(&[sat16(x), sat16(y)]);
            }
            Cmd::Attitude(i) => {
                let scale = p0;
                let mut m = [0i32; 9];
                for col in 0..3 {
                    let mut e = [0i64; 3];
                    e[col] = 0x7FFF;
                    let v = Self::rotate3(
                        e,
                        self.params[1] as i32,
                        self.params[2] as i32,
                        self.params[3] as i32,
                    );
                    for (row, x) in v.iter().enumerate() {
                        m[row * 3 + col] = ((x * scale) >> 15) as i32;
                    }
                }
                self.mats[i] = m;
            }
            Cmd::Objective(i) => {
                let r = self.mat_apply(i, [p0, p1, p2], false);
                self.set_out(&r);
            }
            Cmd::Subjective(i) => {
                let r = self.mat_apply(i, [p0, p1, p2], true);
                self.set_out(&r);
            }
            Cmd::Scalar(i) => {
                let m = &self.mats[i];
                let acc = p0 * m[0] as i64 + p1 * m[1] as i64 + p2 * m[2] as i64;
                self.set_out(&[sat16(acc >> 15)]);
            }
            // Formula not available from sources: angles are returned unchanged.
            Cmd::Gyrate => self.set_out(&[self.params[0], self.params[1], self.params[2]]),
            Cmd::MemoryTest => self.set_out(&[0]),
            Cmd::RomDump => self.set_out(&[]),
        }
    }

    /// Computes the raster result for the current row (`raster_vs`).
    pub(super) fn raster_out(&mut self) {
        let r = self.cam.raster_row(self.raster_vs as i64);
        self.set_out(&r);
    }
}
