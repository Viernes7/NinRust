//! Arithmetic, logic, shift and compare operations on values.

use super::decode::Op;
use super::{Cpu, FLAG_C, FLAG_N, FLAG_V, FLAG_Z};

impl Cpu {
    /// Sets or clears a flag.
    pub(super) fn set_flag(&mut self, flag: u8, on: bool) {
        if on {
            self.regs.p |= flag;
        } else {
            self.regs.p &= !flag;
        }
    }

    /// Updates N and Z from a value.
    pub(super) fn set_nz(&mut self, v: u8) {
        self.set_flag(FLAG_Z, v == 0);
        self.set_flag(FLAG_N, v & 0x80 != 0);
    }

    pub(super) fn carry(&self) -> u8 {
        self.regs.p & FLAG_C
    }

    /// Binary add with carry.
    pub(super) fn adc(&mut self, v: u8) {
        let a = self.regs.a;
        let sum = u16::from(a) + u16::from(v) + u16::from(self.carry());
        let r = sum as u8;
        self.set_flag(FLAG_C, sum > 0xFF);
        self.set_flag(FLAG_V, (a ^ r) & (v ^ r) & 0x80 != 0);
        self.regs.a = r;
        self.set_nz(r);
    }

    /// Compare a register with a value.
    pub(super) fn compare(&mut self, reg: u8, v: u8) {
        self.set_flag(FLAG_C, reg >= v);
        self.set_nz(reg.wrapping_sub(v));
    }

    pub(super) fn asl(&mut self, v: u8) -> u8 {
        self.set_flag(FLAG_C, v & 0x80 != 0);
        let r = v << 1;
        self.set_nz(r);
        r
    }

    pub(super) fn lsr(&mut self, v: u8) -> u8 {
        self.set_flag(FLAG_C, v & 1 != 0);
        let r = v >> 1;
        self.set_nz(r);
        r
    }

    pub(super) fn rol(&mut self, v: u8) -> u8 {
        let c = self.carry();
        self.set_flag(FLAG_C, v & 0x80 != 0);
        let r = v << 1 | c;
        self.set_nz(r);
        r
    }

    pub(super) fn ror(&mut self, v: u8) -> u8 {
        let c = self.carry();
        self.set_flag(FLAG_C, v & 1 != 0);
        let r = v >> 1 | c << 7;
        self.set_nz(r);
        r
    }

    /// Applies a read operation to the fetched operand.
    pub(super) fn apply_read(&mut self, op: Op, v: u8) {
        match op {
            Op::Lda => {
                self.regs.a = v;
                self.set_nz(v);
            }
            Op::Ldx => {
                self.regs.x = v;
                self.set_nz(v);
            }
            Op::Ldy => {
                self.regs.y = v;
                self.set_nz(v);
            }
            Op::And => {
                self.regs.a &= v;
                self.set_nz(self.regs.a);
            }
            Op::Ora => {
                self.regs.a |= v;
                self.set_nz(self.regs.a);
            }
            Op::Eor => {
                self.regs.a ^= v;
                self.set_nz(self.regs.a);
            }
            Op::Adc => self.adc(v),
            Op::Sbc => self.adc(!v),
            Op::Cmp => self.compare(self.regs.a, v),
            Op::Cpx => self.compare(self.regs.x, v),
            Op::Cpy => self.compare(self.regs.y, v),
            Op::Bit => {
                self.set_flag(FLAG_Z, self.regs.a & v == 0);
                self.set_flag(FLAG_N, v & 0x80 != 0);
                self.set_flag(FLAG_V, v & 0x40 != 0);
            }
            Op::Nop => {}
            _ => self.apply_read_unofficial(op, v),
        }
    }

    /// Computes the result of a read-modify-write (or accumulator) operation.
    pub(super) fn rmw_value(&mut self, op: Op, v: u8) -> u8 {
        match op {
            Op::Asl => self.asl(v),
            Op::Lsr => self.lsr(v),
            Op::Rol => self.rol(v),
            Op::Ror => self.ror(v),
            Op::Inc => {
                let r = v.wrapping_add(1);
                self.set_nz(r);
                r
            }
            Op::Dec => {
                let r = v.wrapping_sub(1);
                self.set_nz(r);
                r
            }
            _ => self.rmw_unofficial(op, v),
        }
    }
}
