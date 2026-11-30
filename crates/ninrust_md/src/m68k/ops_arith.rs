//! Add, subtract, compare, negate and multiply/divide instructions.

use super::ea::Ea;
use super::sr::{C, N, Sz, V, X, Z};
use super::{Bus, M68k};

impl M68k {
    /// Adds `s` to `d`; `ext` adds the X flag and keeps Z sticky.
    pub(crate) fn add_core(&mut self, s: u32, d: u32, sz: Sz, ext: bool) -> u32 {
        let m = u64::from(sz.mask());
        let cin = u64::from(ext && self.flag(X));
        let full = (u64::from(d) & m) + (u64::from(s) & m) + cin;
        let r = (full & m) as u32;
        let c = full > m;
        self.setf(V, (!(s ^ d) & (s ^ r) & sz.msb()) != 0);
        self.setf(C, c);
        self.setf(X, c);
        self.setf(N, r & sz.msb() != 0);
        if !ext || r != 0 {
            self.setf(Z, r == 0);
        }
        r
    }

    /// Computes `d - s`; `ext` subtracts X and keeps Z sticky, `store_x` updates X.
    pub(crate) fn sub_core(&mut self, s: u32, d: u32, sz: Sz, ext: bool, store_x: bool) -> u32 {
        let m = u64::from(sz.mask());
        let cin = u64::from(ext && self.flag(X));
        let r = (u64::from(d) & m)
            .wrapping_sub(u64::from(s) & m)
            .wrapping_sub(cin);
        let c = (u64::from(s) & m) + cin > (u64::from(d) & m);
        let r = (r & m) as u32;
        self.setf(V, ((s ^ d) & (r ^ d) & sz.msb()) != 0);
        self.setf(C, c);
        if store_x {
            self.setf(X, c);
        }
        self.setf(N, r & sz.msb() != 0);
        if !ext || r != 0 {
            self.setf(Z, r == 0);
        }
        r
    }

    /// Extra internal cycles of long ALU operations into a data register.
    fn long_idle(&mut self, sz: Sz, ea: Ea) {
        if sz == Sz::L {
            self.cyc += if Self::is_reg_or_imm(ea) { 4 } else { 2 };
        }
    }

    /// ADD/SUB/ADDA/SUBA/ADDX/SUBX (groups 0x9 and 0xD).
    pub(crate) fn op_addsub(&mut self, b: Bus, op: u16, add: bool) {
        let reg = usize::from((op >> 9) & 7);
        let opm = (op >> 6) & 7;
        let (mode, r) = ((op >> 3) & 7, op & 7);
        match opm {
            0..=2 => {
                let sz = Sz::from_bits(opm).unwrap_or(Sz::B);
                let e = self.ea(b, mode, r, sz);
                let s = self.read_ea(b, e, sz);
                let d = self.d[reg] & sz.mask();
                let res = if add {
                    self.add_core(s, d, sz, false)
                } else {
                    self.sub_core(s, d, sz, false, true)
                };
                self.d[reg] = (self.d[reg] & !sz.mask()) | res;
                self.long_idle(sz, e);
            }
            3 | 7 => {
                let sz = if opm == 3 { Sz::W } else { Sz::L };
                let e = self.ea(b, mode, r, sz);
                let s = sz.sext(self.read_ea(b, e, sz));
                if self.fault.is_some() {
                    return;
                }
                let a = self.ar(reg);
                self.set_ar(
                    reg,
                    if add {
                        a.wrapping_add(s)
                    } else {
                        a.wrapping_sub(s)
                    },
                );
                self.cyc += if sz == Sz::W || Self::is_reg_or_imm(e) {
                    4
                } else {
                    2
                };
            }
            _ => {
                let sz = Sz::from_bits(opm - 4).unwrap_or(Sz::B);
                if mode <= 1 {
                    self.op_addx(b, op, sz, add);
                    return;
                }
                let e = self.ea(b, mode, r, sz);
                let d = self.read_ea(b, e, sz);
                let s = self.d[reg] & sz.mask();
                let res = if add {
                    self.add_core(s, d, sz, false)
                } else {
                    self.sub_core(s, d, sz, false, true)
                };
                self.write_ea(b, e, sz, res);
            }
        }
    }

    /// ADDX/SUBX in register or `-(Ay),-(Ax)` form.
    pub(crate) fn op_addx(&mut self, b: Bus, op: u16, sz: Sz, add: bool) {
        let rx = usize::from((op >> 9) & 7);
        let ry = usize::from(op & 7);
        if op & 8 == 0 {
            let (s, d) = (self.d[ry] & sz.mask(), self.d[rx] & sz.mask());
            let res = if add {
                self.add_core(s, d, sz, true)
            } else {
                self.sub_core(s, d, sz, true, true)
            };
            self.d[rx] = (self.d[rx] & !sz.mask()) | res;
            if sz == Sz::L {
                self.cyc += 4;
            }
        } else {
            let sa = self.predec(ry, sz);
            let s = self.read(b, sa, sz);
            let da = self.predec(rx, sz);
            let d = self.read(b, da, sz);
            let res = if add {
                self.add_core(s, d, sz, true)
            } else {
                self.sub_core(s, d, sz, true, true)
            };
            self.write(b, da, sz, res, true);
            self.cyc += 2;
        }
    }

    /// CMP/CMPA/CMPM/EOR (group 0xB).
    pub(crate) fn op_group_b(&mut self, b: Bus, op: u16) {
        let reg = usize::from((op >> 9) & 7);
        let opm = (op >> 6) & 7;
        let (mode, r) = ((op >> 3) & 7, op & 7);
        match opm {
            0..=2 => {
                let sz = Sz::from_bits(opm).unwrap_or(Sz::B);
                let e = self.ea(b, mode, r, sz);
                let s = self.read_ea(b, e, sz);
                let d = self.d[reg] & sz.mask();
                self.sub_core(s, d, sz, false, false);
                if sz == Sz::L {
                    self.cyc += 2;
                }
            }
            3 | 7 => {
                let sz = if opm == 3 { Sz::W } else { Sz::L };
                let e = self.ea(b, mode, r, sz);
                let s = sz.sext(self.read_ea(b, e, sz));
                let a = self.ar(reg);
                self.sub_core(s, a, Sz::L, false, false);
                self.cyc += 2;
            }
            _ => {
                let sz = Sz::from_bits(opm - 4).unwrap_or(Sz::B);
                if mode == 1 {
                    let sa = self.postinc(usize::from(r), sz);
                    let s = self.read(b, sa, sz);
                    let da = self.postinc(reg, sz);
                    let d = self.read(b, da, sz);
                    self.sub_core(s, d, sz, false, false);
                } else {
                    let e = self.ea(b, mode, r, sz);
                    let d = self.read_ea(b, e, sz);
                    let res = d ^ (self.d[reg] & sz.mask());
                    self.logic_flags(res, sz);
                    self.write_ea(b, e, sz, res);
                    if sz == Sz::L && matches!(e, Ea::Dn(_)) {
                        self.cyc += 4;
                    }
                }
            }
        }
    }

    /// ADDQ/SUBQ.
    pub(crate) fn op_addq(&mut self, b: Bus, op: u16) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            return;
        };
        let q = u32::from((op >> 9) & 7);
        let q = if q == 0 { 8 } else { q };
        let sub = op & 0x100 != 0;
        let e = self.ea(b, (op >> 3) & 7, op & 7, sz);
        if let Ea::An(r) = e {
            let a = self.ar(r);
            self.set_ar(
                r,
                if sub {
                    a.wrapping_sub(q)
                } else {
                    a.wrapping_add(q)
                },
            );
            self.cyc += if sz == Sz::L { 2 } else { 4 };
            return;
        }
        let d = self.read_ea(b, e, sz);
        let res = if sub {
            self.sub_core(q, d, sz, false, true)
        } else {
            self.add_core(q, d, sz, false)
        };
        self.write_ea(b, e, sz, res);
        if sz == Sz::L && matches!(e, Ea::Dn(_)) {
            self.cyc += 4;
        }
    }

    /// ORI/ANDI/SUBI/ADDI/EORI/CMPI with an immediate operand.
    pub(crate) fn op_immediate(&mut self, b: Bus, op: u16) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            self.illegal();
            return;
        };
        let kind = (op >> 9) & 7;
        let imm = if sz == Sz::L {
            self.fetch32(b)
        } else {
            u32::from(self.fetch16(b)) & sz.mask()
        };
        let e = self.ea(b, (op >> 3) & 7, op & 7, sz);
        let d = self.read_ea(b, e, sz);
        let res = match kind {
            0 => d | imm,
            1 => d & imm,
            2 => self.sub_core(imm, d, sz, false, true),
            3 => self.add_core(imm, d, sz, false),
            5 => d ^ imm,
            _ => self.sub_core(imm, d, sz, false, false),
        };
        if matches!(kind, 0 | 1 | 5) {
            self.logic_flags(res, sz);
        }
        let is_dn = matches!(e, Ea::Dn(_));
        if kind == 6 {
            if sz == Sz::L && is_dn {
                self.cyc += 2;
            }
            return;
        }
        self.write_ea(b, e, sz, res);
        if sz == Sz::L && is_dn {
            self.cyc += 4;
        }
    }

    /// NEG and NEGX.
    pub(crate) fn op_neg(&mut self, b: Bus, op: u16, extended: bool) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            return;
        };
        let e = self.ea(b, (op >> 3) & 7, op & 7, sz);
        let d = self.read_ea(b, e, sz);
        let res = self.sub_core(d, 0, sz, extended, true);
        self.write_ea(b, e, sz, res);
        if sz == Sz::L && matches!(e, Ea::Dn(_)) {
            self.cyc += 2;
        }
    }

    /// MULU and MULS.
    pub(crate) fn op_mul(&mut self, b: Bus, op: u16, signed: bool) {
        let reg = usize::from((op >> 9) & 7);
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        let s = self.read_ea(b, e, Sz::W) & 0xFFFF;
        let d = self.d[reg] & 0xFFFF;
        let (res, n) = if signed {
            let r = i32::from(s as u16 as i16).wrapping_mul(i32::from(d as u16 as i16)) as u32;
            (r, (((s << 1) ^ s) & 0xFFFF).count_ones())
        } else {
            (s * d, s.count_ones())
        };
        self.d[reg] = res;
        self.logic_flags(res, Sz::L);
        self.cyc += 34 + 2 * n;
    }

    /// DIVU and DIVS.
    pub(crate) fn op_div(&mut self, b: Bus, op: u16, signed: bool) {
        let reg = usize::from((op >> 9) & 7);
        let e = self.ea(b, (op >> 3) & 7, op & 7, Sz::W);
        let s = self.read_ea(b, e, Sz::W) & 0xFFFF;
        if s == 0 {
            let pc = self.pc;
            self.raise(5, pc, 14);
            return;
        }
        let dividend = self.d[reg];
        let total;
        let result = if signed {
            let (n, dv) = (i64::from(dividend as i32), i64::from(s as u16 as i16));
            total = if (-32768..=32767).contains(&(n / dv)) {
                cycles_divs(dividend as i32, s as u16 as i16)
            } else {
                (8 + u32::from((dividend as i32) < 0)) * 2
            };
            let (q, rem) = (n / dv, n % dv);
            if (-32768..=32767).contains(&q) {
                Some((q as u32 & 0xFFFF, rem as u32 & 0xFFFF))
            } else {
                None
            }
        } else {
            total = cycles_divu(dividend, s as u16);
            let (q, rem) = (dividend / s, dividend % s);
            if q <= 0xFFFF { Some((q, rem)) } else { None }
        };
        match result {
            Some((q, rem)) => {
                self.d[reg] = (rem << 16) | q;
                self.setf(N, q & 0x8000 != 0);
                self.setf(Z, q == 0);
                self.sr &= !(V | C);
            }
            None => {
                self.setf(V, true);
                self.setf(C, false);
            }
        }
        self.cyc += total.saturating_sub(4);
    }
}

/// Cycle count of DIVU (total for a register source), data-dependent.
fn cycles_divu(dividend: u32, divisor: u16) -> u32 {
    let hd = u32::from(divisor) << 16;
    if dividend >> 16 >= u32::from(divisor) {
        return 10;
    }
    let mut m = 38u32;
    let mut q = dividend;
    for _ in 0..15 {
        let top = q & 0x8000_0000 != 0;
        q <<= 1;
        if top {
            q = q.wrapping_sub(hd);
        } else {
            m += 2;
            if q >= hd {
                q = q.wrapping_sub(hd);
                m -= 1;
            }
        }
    }
    m * 2
}

/// Cycle count of DIVS (total for a register source), data-dependent.
fn cycles_divs(dividend: i32, divisor: i16) -> u32 {
    let mut m = 6u32;
    if dividend < 0 {
        m += 1;
    }
    let ad = dividend.unsigned_abs();
    let av = u32::from(divisor.unsigned_abs());
    if ad >> 16 >= av {
        return (m + 2) * 2;
    }
    let mut quot = (ad / av) as u16;
    m += 55;
    if divisor >= 0 {
        if dividend >= 0 {
            m -= 1;
        } else {
            m += 1;
        }
    }
    for _ in 0..15 {
        if (quot as i16) >= 0 {
            m += 1;
        }
        quot <<= 1;
    }
    m * 2
}
