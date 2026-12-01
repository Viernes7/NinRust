//! Bit operations, 16-bit operations and the arithmetic oddities (MUL, DIV, DAA, DAS, XCN).

use super::flags::*;
use super::{Smp, SmpBus};

impl Smp {
    fn word_nz(&mut self, v: u16) {
        self.set_flag(N, v & 0x8000 != 0);
        self.set_flag(Z, v == 0);
    }

    /// Reads a 16-bit value from the direct page (second byte wraps in the page).
    fn read_dp16<B: SmpBus>(&mut self, b: &mut B, d: u8, gap: bool) -> u16 {
        let lo = self.rd(b, self.dp(d)) as u16;
        if gap {
            self.idl(b);
        }
        lo | ((self.rd(b, self.dp(d.wrapping_add(1))) as u16) << 8)
    }

    pub(super) fn exec_misc<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        match op {
            0x0A | 0x2A | 0x4A | 0x6A | 0x8A | 0xAA | 0xCA | 0xEA => self.bit_op(b, op),
            0x0E | 0x4E => {
                let a = self.fetch16(b);
                let v = self.rd(b, a);
                self.rd(b, a);
                self.set_nz(self.regs.a.wrapping_sub(v));
                self.wr(
                    b,
                    a,
                    if op == 0x0E {
                        v | self.regs.a
                    } else {
                        v & !self.regs.a
                    },
                );
            }
            0xBA => {
                let d = self.fetch(b);
                let v = self.read_dp16(b, d, true);
                self.set_ya(v);
                self.word_nz(v);
            }
            0xDA => {
                let d = self.fetch(b);
                let a = self.dp(d);
                self.rd(b, a);
                self.wr(b, a, self.regs.a);
                self.wr(b, self.dp(d.wrapping_add(1)), self.regs.y);
            }
            0x7A | 0x9A | 0x5A => {
                let d = self.fetch(b);
                let v = self.read_dp16(b, d, op != 0x5A);
                let ya = self.ya();
                match op {
                    0x7A => {
                        let r = self.addw(ya, v);
                        self.set_ya(r);
                    }
                    0x9A => {
                        let r = self.subw(ya, v);
                        self.set_ya(r);
                    }
                    _ => self.cmpw(ya, v),
                }
            }
            0x3A | 0x1A => {
                let d = self.fetch(b);
                let delta: u8 = if op == 0x3A { 1 } else { 0xFF };
                let lo = self.rd(b, self.dp(d)).wrapping_add(delta);
                self.wr(b, self.dp(d), lo);
                let hi_a = self.dp(d.wrapping_add(1));
                let carry = if op == 0x3A { lo == 0 } else { lo == 0xFF };
                let hi = self.rd(b, hi_a).wrapping_add(if carry { delta } else { 0 });
                self.wr(b, hi_a, hi);
                self.word_nz(lo as u16 | ((hi as u16) << 8));
            }
            0xCF => {
                for _ in 0..8 {
                    self.idl(b);
                }
                let p = self.regs.y as u16 * self.regs.a as u16;
                self.set_ya(p);
                self.set_nz(self.regs.y);
            }
            0x9E => {
                for _ in 0..11 {
                    self.idl(b);
                }
                self.div();
            }
            0xDF | 0xBE => {
                self.idl(b);
                self.idl(b);
                if op == 0xDF {
                    self.daa();
                } else {
                    self.das();
                }
            }
            _ => {
                // 0x9F XCN A
                for _ in 0..4 {
                    self.idl(b);
                }
                self.regs.a = self.regs.a.rotate_left(4);
                self.set_nz(self.regs.a);
            }
        }
    }

    /// AND1/OR1/EOR1/MOV1/NOT1 on `addr.bit` (13-bit address, 3-bit bit index).
    fn bit_op<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        let w = self.fetch16(b);
        let addr = w & 0x1FFF;
        let bit = (w >> 13) as u8;
        let v = self.rd(b, addr);
        let m = (v >> bit) & 1 != 0;
        let c = self.flag(C);
        match op {
            0x0A => {
                self.idl(b);
                self.set_flag(C, c | m);
            }
            0x2A => {
                self.idl(b);
                self.set_flag(C, c | !m);
            }
            0x4A => self.set_flag(C, c & m),
            0x6A => self.set_flag(C, c & !m),
            0x8A => {
                self.idl(b);
                self.set_flag(C, c ^ m);
            }
            0xAA => self.set_flag(C, m),
            0xCA => {
                self.idl(b);
                let r = if c { v | (1 << bit) } else { v & !(1 << bit) };
                self.wr(b, addr, r);
            }
            _ => self.wr(b, addr, v ^ (1 << bit)),
        }
    }
}
