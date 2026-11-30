//! Packed BCD instructions: ABCD, SBCD and NBCD.

use super::ea::Ea;
use super::sr::{C, N, Sz, V, X, Z};
use super::{Bus, M68k};

impl M68k {
    /// Decimal addition of two bytes plus X.
    fn abcd_core(&mut self, s: u32, d: u32) -> u32 {
        let x = u32::from(self.flag(X));
        let bin = s + d + x;
        let mut res = bin;
        if (s & 0xF) + (d & 0xF) + x > 9 {
            res += 6;
        }
        let c = res > 0x9F;
        if c {
            res = res.wrapping_sub(0xA0);
        }
        self.finish_bcd(res, !bin & res, c)
    }

    /// Decimal subtraction `d - s - X`.
    fn sbcd_core(&mut self, s: u32, d: u32) -> u32 {
        let x = u32::from(self.flag(X));
        let bin = d.wrapping_sub(s).wrapping_sub(x);
        let mut res = bin;
        if (d & 0xF) < (s & 0xF) + x {
            res = res.wrapping_sub(6);
        }
        let borrow = d < s + x;
        let c = borrow || (res as i32) < 0;
        if borrow {
            res = res.wrapping_sub(0x60);
        }
        self.finish_bcd(res, bin & !res, c)
    }

    /// Sets flags shared by the BCD operations and returns the byte result.
    fn finish_bcd(&mut self, res: u32, v: u32, c: bool) -> u32 {
        let res8 = res & 0xFF;
        self.setf(C, c);
        self.setf(X, c);
        self.setf(V, v & 0x80 != 0);
        self.setf(N, res8 & 0x80 != 0);
        if res8 != 0 {
            self.setf(Z, false);
        }
        res8
    }

    /// ABCD (`is_add`) and SBCD in register or `-(Ay),-(Ax)` form.
    pub(crate) fn op_bcd(&mut self, b: Bus, op: u16, is_add: bool) {
        let rx = usize::from((op >> 9) & 7);
        let ry = usize::from(op & 7);
        if op & 8 == 0 {
            let (s, d) = (self.d[ry] & 0xFF, self.d[rx] & 0xFF);
            let r = if is_add {
                self.abcd_core(s, d)
            } else {
                self.sbcd_core(s, d)
            };
            self.d[rx] = (self.d[rx] & !0xFF) | r;
            self.cyc += 2;
        } else {
            let sa = self.predec(ry, Sz::B);
            let s = u32::from(self.rd8(b, sa));
            let da = self.predec(rx, Sz::B);
            let d = u32::from(self.rd8(b, da));
            let r = if is_add {
                self.abcd_core(s, d)
            } else {
                self.sbcd_core(s, d)
            };
            self.wr8(b, da, r as u8);
            self.cyc += 2;
        }
    }

    /// NBCD.
    pub(crate) fn op_nbcd(&mut self, b: Bus, op: u16) {
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::B);
        let s = self.read_ea(b, e, Sz::B);
        let r = self.sbcd_core(s, 0);
        self.write_ea(b, e, Sz::B, r);
        if matches!(e, Ea::Dn(_)) {
            self.cyc += 2;
        }
    }
}
