//! Perspective model for the projection commands (parameter, raster, project, target).
//!
//! Convention of the chip: `Azs` is the zenith angle (angle between the vertical and the
//! line from the focus `F` to the eye, so 0 looks straight down and values near a quarter
//! turn look almost horizontally) and `Aas` the azimuth in the ground plane. The eye sits
//! `Lfe` away from `F` along `N = (-sin Azs sin Aas, sin Azs cos Aas, cos Azs)`; the screen
//! plane is `Les` in front of the eye, towards `F`. The ground is the plane `Z = 0`. Screen
//! coordinates are relative to the screen centre (`v` positive = down). The raster
//! command returns the mode 7 matrix of one screen row: with the row's `1/depth` factor
//! `K = 256 * CentreZ / (Vs sin Azs + Les cos Azs)` it is `A = K cos Aas`, `C = K sin Aas`,
//! `B = -L sin Aas`, `D = L cos Aas` where `L = K / cos Azs`.

use super::math::{cos16, sat16, sin16};
use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Camera set up by the parameter command.
#[derive(Default, Clone, Copy)]
pub struct Camera {
    pub les: i64,
    pub eye: [i64; 3],
    pub sa: i64,
    pub ca: i64,
    /// Sine of the zenith angle (Q15).
    pub s: i64,
    /// Cosine of the zenith angle (Q15).
    pub c: i64,
}

impl Camera {
    /// Builds the camera from the parameter command inputs.
    pub fn set(&mut self, f: [i64; 3], lfe: i64, les: i64, aas: i32, azs: i32) {
        self.les = les;
        self.sa = sin16(aas) as i64;
        self.ca = cos16(aas) as i64;
        self.s = sin16(azs) as i64;
        self.c = cos16(azs) as i64;
        let back = |k: i64| (lfe * k) >> 15;
        self.eye = [
            f[0] - ((back(self.s) * self.sa) >> 15),
            f[1] + ((back(self.s) * self.ca) >> 15),
            f[2] + back(self.c),
        ];
    }

    /// Unit vector (Q15) from the eye through the screen centre.
    fn forward(&self) -> [i64; 3] {
        [
            (self.s * self.sa) >> 15,
            -((self.s * self.ca) >> 15),
            -self.c,
        ]
    }

    /// Unit vector (Q15) pointing down the screen.
    fn down(&self) -> [i64; 3] {
        [
            -((self.c * self.sa) >> 15),
            (self.c * self.ca) >> 15,
            -self.s,
        ]
    }

    /// Unit vector (Q15) pointing right on the screen.
    fn right(&self) -> [i64; 3] {
        [self.ca, self.sa, 0]
    }

    /// Value added to `Vs sin Azs` in the depth term of a screen row.
    fn voffset(&self) -> i64 {
        (self.les * self.c) >> 15
    }

    /// Raster numbers `(Vof, Vva)`: the offset (zero unless the zenith angle is clipped,
    /// which is not modelled) and the row of the horizon relative to the screen centre.
    pub fn horizon(&self) -> (i16, i16) {
        let vva = if self.s == 0 {
            i16::MAX
        } else {
            sat16(-((self.voffset() << 15) / self.s))
        };
        (0, vva)
    }

    /// Ground point seen at screen offset `(h, v)`, if the ray reaches the ground.
    pub fn target(&self, h: i64, v: i64) -> Option<(i64, i64)> {
        let (d, w, r) = (self.forward(), self.down(), self.right());
        let dir = |i: usize| self.les * d[i] + v * w[i] + h * r[i];
        let dz = dir(2);
        if dz >= 0 || self.eye[2] <= 0 {
            return None;
        }
        let ez = self.eye[2];
        let hit = |i: usize| self.eye[i] + dir(i) * ez / -dz;
        Some((hit(0), hit(1)))
    }

    /// Mode 7 style coefficients `(A, B, C, D)` (8.8 fixed) for screen row `vs`.
    pub fn raster_row(&self, vs: i64) -> [i16; 4] {
        let den = ((vs * self.s) >> 15) + self.voffset();
        let k = if den == 0 {
            i64::from(i16::MAX)
        } else {
            ((self.eye[2] << 8) / den).clamp(-32767, 32767)
        };
        let l = if self.c == 0 {
            k.signum() * 32767
        } else {
            ((k << 15) / self.c).clamp(-32767, 32767)
        };
        [
            sat16((k * self.ca) >> 15),
            sat16(-((l * self.sa) >> 15)),
            sat16((k * self.sa) >> 15),
            sat16((l * self.ca) >> 15),
        ]
    }

    /// Projects a ground-space point to `(H, V, M)` relative to the screen centre.
    pub fn project(&self, p: [i64; 3]) -> [i16; 3] {
        let rel = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
        let dot = |u: [i64; 3]| rel[0] * u[0] + rel[1] * u[1] + rel[2] * u[2];
        let depth = dot(self.forward());
        if depth <= 0 {
            return [0, 0, 0];
        }
        let h = self.les * dot(self.right()) / depth;
        let v = self.les * dot(self.down()) / depth;
        let m = (self.les << 23) / depth;
        [sat16(h), sat16(v), sat16(m)]
    }

    /// Saves the camera.
    pub fn save(&self, w: &mut StateWriter) {
        for v in [self.les, self.sa, self.ca, self.s, self.c] {
            w.write_i32(v as i32);
        }
        for v in self.eye {
            w.write_i32(v as i32);
        }
    }

    /// Loads the camera.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for v in [
            &mut self.les,
            &mut self.sa,
            &mut self.ca,
            &mut self.s,
            &mut self.c,
        ] {
            *v = r.read_i32()? as i64;
        }
        for v in &mut self.eye {
            *v = r.read_i32()? as i64;
        }
        Ok(())
    }
}
