//! Shift and rotate instructions.

use super::sr::{C, Sz, V, X};
use super::{Bus, M68k};

impl M68k {
    /// Shifts or rotates `v` by `n` positions; `kind` is 0 AS, 1 LS, 2 ROX, 3 RO.
    fn shift_core(&mut self, kind: u16, left: bool, v: u32, n: u32, sz: Sz) -> u32 {
        let (m, msb) = (sz.mask(), sz.msb());
        let mut v = v & m;
        let mut c = false;
        let mut x = self.flag(X);
        let mut ovf = false;
        for _ in 0..n {
            match (kind, left) {
                (0, true) => {
                    c = v & msb != 0;
                    let nv = (v << 1) & m;
                    ovf |= (nv ^ v) & msb != 0;
                    v = nv;
                }
                (0, false) => {
                    c = v & 1 != 0;
                    v = (v >> 1) | (v & msb);
                }
                (1, true) => {
                    c = v & msb != 0;
                    v = (v << 1) & m;
                }
                (1, false) => {
                    c = v & 1 != 0;
                    v >>= 1;
                }
                (2, true) => {
                    c = v & msb != 0;
                    v = ((v << 1) & m) | u32::from(x);
                    x = c;
                }
                (2, false) => {
                    c = v & 1 != 0;
                    v = (v >> 1) | if x { msb } else { 0 };
                    x = c;
                }
                (_, true) => {
                    c = v & msb != 0;
                    v = ((v << 1) & m) | u32::from(c);
                }
                (_, false) => {
                    c = v & 1 != 0;
                    v = (v >> 1) | if c { msb } else { 0 };
                }
            }
        }
        if kind == 0 && !left && n > sz.bits() {
            c = false;
        }
        self.nz(v, sz);
        self.setf(V, ovf);
        if n == 0 {
            self.setf(C, kind == 2 && x);
        } else {
            self.setf(C, c);
            if kind != 3 {
                self.setf(X, c);
            }
        }
        v
    }

    /// Register shifts and rotates (group 0xE, size field != 3).
    pub(crate) fn op_shift_reg(&mut self, op: u16) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            return;
        };
        let r = usize::from(op & 7);
        let cnt = u32::from((op >> 9) & 7);
        let n = if op & 0x20 != 0 {
            self.d[cnt as usize] & 63
        } else if cnt == 0 {
            8
        } else {
            cnt
        };
        let res = self.shift_core((op >> 3) & 3, op & 0x100 != 0, self.d[r], n, sz);
        self.d[r] = (self.d[r] & !sz.mask()) | res;
        self.cyc += if sz == Sz::L { 4 } else { 2 } + 2 * n;
    }

    /// Memory shifts and rotates by one bit (word size).
    pub(crate) fn op_shift_mem(&mut self, b: Bus, op: u16) {
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        let v = self.read_ea(b, e, Sz::W);
        let res = self.shift_core((op >> 9) & 3, op & 0x100 != 0, v, 1, Sz::W);
        self.write_ea(b, e, Sz::W, res);
    }
}
