//! AND, OR, NOT, TST, CLR, EXT, SWAP and EXG.

use super::ea::Ea;
use super::sr::Sz;
use super::{Bus, M68k};

impl M68k {
    /// Group 0x8 (OR/DIVU/DIVS/SBCD) and group 0xC (AND/MULU/MULS/ABCD/EXG).
    pub(crate) fn op_or_and(&mut self, b: Bus, op: u16, is_and: bool) {
        let reg = usize::from((op >> 9) & 7);
        let opm = (op >> 6) & 7;
        let (mode, r) = ((op >> 3) & 7, op & 7);
        match opm {
            3 => {
                if is_and {
                    self.op_mul(b, op, false);
                } else {
                    self.op_div(b, op, false);
                }
            }
            7 => {
                if is_and {
                    self.op_mul(b, op, true);
                } else {
                    self.op_div(b, op, true);
                }
            }
            4 if mode <= 1 => self.op_bcd(b, op, is_and),
            5 | 6 if is_and && mode <= 1 => self.op_exg(op),
            _ => {
                let sz = Sz::from_bits(opm & 3).unwrap_or(Sz::B);
                let e = self.ea(b, mode, r, sz);
                let f = |x: u32, y: u32| if is_and { x & y } else { x | y };
                if opm < 3 {
                    let s = self.read_ea(b, e, sz);
                    let res = f(s, self.d[reg] & sz.mask());
                    self.logic_flags(res, sz);
                    self.d[reg] = (self.d[reg] & !sz.mask()) | res;
                    if sz == Sz::L {
                        self.cyc += if Self::is_reg_or_imm(e) { 4 } else { 2 };
                    }
                } else {
                    let d = self.read_ea(b, e, sz);
                    let res = f(d, self.d[reg] & sz.mask());
                    self.logic_flags(res, sz);
                    self.write_ea(b, e, sz, res);
                }
            }
        }
    }

    /// EXG.
    fn op_exg(&mut self, op: u16) {
        let rx = usize::from((op >> 9) & 7);
        let ry = usize::from(op & 7);
        match (op >> 3) & 0x1F {
            0x08 => self.d.swap(rx, ry),
            0x09 => {
                let (x, y) = (self.ar(rx), self.ar(ry));
                self.set_ar(rx, y);
                self.set_ar(ry, x);
            }
            0x11 => {
                let (x, y) = (self.d[rx], self.ar(ry));
                self.d[rx] = y;
                self.set_ar(ry, x);
            }
            _ => self.illegal(),
        }
        self.cyc += 2;
    }

    /// NOT.
    pub(crate) fn op_not(&mut self, b: Bus, op: u16) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            return;
        };
        let e = self.ea(b, (op >> 3) & 7, op & 7, sz);
        let d = self.read_ea(b, e, sz);
        let res = !d & sz.mask();
        self.logic_flags(res, sz);
        self.write_ea(b, e, sz, res);
        if sz == Sz::L && matches!(e, Ea::Dn(_)) {
            self.cyc += 2;
        }
    }

    /// CLR (memory forms read before writing, as the hardware does).
    pub(crate) fn op_clr(&mut self, b: Bus, op: u16) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            return;
        };
        let e = self.ea(b, (op >> 3) & 7, op & 7, sz);
        if !Self::is_reg_or_imm(e) {
            self.read_ea(b, e, sz);
        }
        self.write_ea(b, e, sz, 0);
        self.sr = (self.sr & !(super::sr::N | super::sr::V | super::sr::C)) | super::sr::Z;
        if sz == Sz::L && matches!(e, Ea::Dn(_)) {
            self.cyc += 2;
        }
    }

    /// TST.
    pub(crate) fn op_tst(&mut self, b: Bus, op: u16) {
        let Some(sz) = Sz::from_bits(op >> 6) else {
            return;
        };
        let e = self.ea(b, (op >> 3) & 7, op & 7, sz);
        let v = self.read_ea(b, e, sz);
        self.logic_flags(v, sz);
    }

    /// EXT.W / EXT.L.
    pub(crate) fn op_ext(&mut self, op: u16) {
        let r = usize::from(op & 7);
        if op & 0x40 == 0 {
            let v = u32::from(self.d[r] as u8 as i8 as i16 as u16);
            self.d[r] = (self.d[r] & 0xFFFF_0000) | v;
            self.logic_flags(v, Sz::W);
        } else {
            let v = self.d[r] as u16 as i16 as i32 as u32;
            self.d[r] = v;
            self.logic_flags(v, Sz::L);
        }
    }

    /// SWAP.
    pub(crate) fn op_swap(&mut self, op: u16) {
        let r = usize::from(op & 7);
        let v = self.d[r].rotate_left(16);
        self.d[r] = v;
        self.logic_flags(v, Sz::L);
    }
}
