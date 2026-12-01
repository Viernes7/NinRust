//! Flag helpers and ALU primitives of the SPC700.

use super::{Smp, flags::*};

impl Smp {
    pub(super) fn flag(&self, m: u8) -> bool {
        self.regs.psw & m != 0
    }

    pub(super) fn set_flag(&mut self, m: u8, on: bool) {
        if on {
            self.regs.psw |= m;
        } else {
            self.regs.psw &= !m;
        }
    }

    pub(super) fn set_nz(&mut self, v: u8) {
        self.set_flag(N, v & 0x80 != 0);
        self.set_flag(Z, v == 0);
    }

    pub(super) fn adc(&mut self, a: u8, b: u8) -> u8 {
        let c = self.flag(C) as u8;
        let sum = a as u16 + b as u16 + c as u16;
        let r = sum as u8;
        self.set_flag(V, !(a ^ b) & (a ^ r) & 0x80 != 0);
        self.set_flag(H, (a & 0xF) + (b & 0xF) + c > 0xF);
        self.set_flag(C, sum > 0xFF);
        self.set_nz(r);
        r
    }

    pub(super) fn sbc(&mut self, a: u8, b: u8) -> u8 {
        self.adc(a, !b)
    }

    pub(super) fn cmp(&mut self, a: u8, b: u8) {
        self.set_flag(C, a >= b);
        self.set_nz(a.wrapping_sub(b));
    }

    /// ALU group selected by opcode bits 7..5: 0 OR, 1 AND, 2 EOR, 3 CMP, 4 ADC, 5 SBC.
    pub(super) fn alu8(&mut self, kind: u8, a: u8, b: u8) -> u8 {
        let r = match kind {
            0 => a | b,
            1 => a & b,
            2 => a ^ b,
            3 => {
                self.cmp(a, b);
                return a;
            }
            4 => return self.adc(a, b),
            _ => return self.sbc(a, b),
        };
        self.set_nz(r);
        r
    }

    /// Shift/inc/dec group: 0 ASL, 1 ROL, 2 LSR, 3 ROR, 4 DEC, 5 INC.
    pub(super) fn shift(&mut self, kind: u8, v: u8) -> u8 {
        let carry_in = self.flag(C) as u8;
        let r = match kind {
            0 | 1 => {
                self.set_flag(C, v & 0x80 != 0);
                (v << 1) | if kind == 1 { carry_in } else { 0 }
            }
            2 | 3 => {
                self.set_flag(C, v & 1 != 0);
                (v >> 1) | if kind == 3 { carry_in << 7 } else { 0 }
            }
            4 => v.wrapping_sub(1),
            _ => v.wrapping_add(1),
        };
        self.set_nz(r);
        r
    }

    pub(super) fn addw(&mut self, a: u16, b: u16) -> u16 {
        self.set_flag(C, false);
        let lo = self.adc(a as u8, b as u8);
        let hi = self.adc((a >> 8) as u8, (b >> 8) as u8);
        let r = lo as u16 | ((hi as u16) << 8);
        self.set_flag(Z, r == 0);
        r
    }

    pub(super) fn subw(&mut self, a: u16, b: u16) -> u16 {
        self.set_flag(C, true);
        let lo = self.sbc(a as u8, b as u8);
        let hi = self.sbc((a >> 8) as u8, (b >> 8) as u8);
        let r = lo as u16 | ((hi as u16) << 8);
        self.set_flag(Z, r == 0);
        r
    }

    pub(super) fn cmpw(&mut self, a: u16, b: u16) {
        self.set_flag(C, a >= b);
        let r = a.wrapping_sub(b);
        self.set_flag(N, r & 0x8000 != 0);
        self.set_flag(Z, r == 0);
    }

    pub(super) fn ya(&self) -> u16 {
        self.regs.a as u16 | ((self.regs.y as u16) << 8)
    }

    pub(super) fn set_ya(&mut self, v: u16) {
        self.regs.a = v as u8;
        self.regs.y = (v >> 8) as u8;
    }

    /// `DIV YA,X`: quotient in A, remainder in Y; overflow case follows the hardware's
    /// wrapped algorithm (quotient above 9 bits yields a deterministic folded result).
    pub(super) fn div(&mut self) {
        let ya = self.ya() as u32;
        let x = self.regs.x as u32;
        self.set_flag(V, self.regs.y >= self.regs.x);
        self.set_flag(H, (self.regs.y & 0xF) >= (self.regs.x & 0xF));
        if (self.regs.y as u32) < (x << 1) {
            // x > y/2 >= 0 here, so x is never zero in this branch.
            self.regs.a = ya.checked_div(x).unwrap_or(0) as u8;
            self.regs.y = ya.checked_rem(x).unwrap_or(0) as u8;
        } else {
            let t = ya.wrapping_sub(x << 9);
            let d = 256 - x;
            self.regs.a = 255u32.wrapping_sub(t / d) as u8;
            self.regs.y = (x + t % d) as u8;
        }
        self.set_nz(self.regs.a);
    }

    pub(super) fn daa(&mut self) {
        if self.flag(C) || self.regs.a > 0x99 {
            self.regs.a = self.regs.a.wrapping_add(0x60);
            self.set_flag(C, true);
        }
        if self.flag(H) || self.regs.a & 0xF > 9 {
            self.regs.a = self.regs.a.wrapping_add(6);
        }
        self.set_nz(self.regs.a);
    }

    pub(super) fn das(&mut self) {
        if !self.flag(C) || self.regs.a > 0x99 {
            self.regs.a = self.regs.a.wrapping_sub(0x60);
            self.set_flag(C, false);
        }
        if !self.flag(H) || self.regs.a & 0xF > 9 {
            self.regs.a = self.regs.a.wrapping_sub(6);
        }
        self.set_nz(self.regs.a);
    }
}
