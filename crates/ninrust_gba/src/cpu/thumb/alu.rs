//! Formats 1-5: shifts, add/subtract, immediate ops, ALU ops, hi-register ops and BX.

use super::super::psr::FLAG_T;
use super::super::shifter::{shift_imm, shift_reg};
use super::super::{Cpu, CpuBus};

/// `a + b + carry` returning (result, carry out, signed overflow).
fn add_c(a: u32, b: u32, c: bool) -> (u32, bool, bool) {
    let sum = u64::from(a) + u64::from(b) + u64::from(c);
    let r = sum as u32;
    (r, sum >> 32 != 0, (!(a ^ b) & (a ^ r)) >> 31 != 0)
}

/// Multiplier early-termination cycles (1..=4) for the multiplier operand.
fn mul_cycles(rs: u32) -> u32 {
    let ext = if rs >> 31 != 0 { !rs } else { rs };
    match ext {
        0..=0xFF => 1,
        0x100..=0xFFFF => 2,
        0x1_0000..=0xFF_FFFF => 3,
        _ => 4,
    }
}

impl Cpu {
    /// Set N, Z, C, V from an addition result and return the value.
    fn flags_arith(&mut self, r: (u32, bool, bool)) -> u32 {
        self.set_nz(r.0);
        self.set_c(r.1);
        self.set_v(r.2);
        r.0
    }

    /// Format 1: LSL/LSR/ASR by immediate.
    pub(super) fn t_shift_imm(&mut self, op: u32) {
        let src = self.regs[((op >> 3) & 7) as usize];
        let (r, c) = shift_imm((op >> 11) & 3, src, (op >> 6) & 0x1F, self.flag_c());
        self.regs[(op & 7) as usize] = r;
        self.set_nz(r);
        self.set_c(c);
    }

    /// Format 2: ADD/SUB with register or 3-bit immediate.
    pub(super) fn t_add_sub(&mut self, op: u32) {
        let a = self.regs[((op >> 3) & 7) as usize];
        let n = (op >> 6) & 7;
        let b = if op & (1 << 10) != 0 {
            n
        } else {
            self.regs[n as usize]
        };
        let r = if op & (1 << 9) != 0 {
            add_c(a, !b, true)
        } else {
            add_c(a, b, false)
        };
        self.regs[(op & 7) as usize] = self.flags_arith(r);
    }

    /// Format 3: MOV/CMP/ADD/SUB with an 8-bit immediate.
    pub(super) fn t_imm8(&mut self, op: u32) {
        let rd = ((op >> 8) & 7) as usize;
        let a = self.regs[rd];
        let imm = op & 0xFF;
        match (op >> 11) & 3 {
            0 => {
                self.set_nz(imm);
                self.regs[rd] = imm;
            }
            1 => {
                let r = add_c(a, !imm, true);
                self.flags_arith(r);
            }
            2 => {
                let r = add_c(a, imm, false);
                self.regs[rd] = self.flags_arith(r);
            }
            _ => {
                let r = add_c(a, !imm, true);
                self.regs[rd] = self.flags_arith(r);
            }
        }
    }

    /// Format 4: register ALU operations.
    pub(super) fn t_alu<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let rd = (op & 7) as usize;
        let a = self.regs[rd];
        let b = self.regs[((op >> 3) & 7) as usize];
        let c = self.flag_c();
        let opc = (op >> 6) & 0xF;
        let logic = |s: &mut Cpu, r: u32| {
            s.set_nz(r);
            r
        };
        let shift = |s: &mut Cpu, bus: &mut B, kind: u32| {
            bus.idle(1);
            let (r, co) = shift_reg(kind, a, b & 0xFF, c);
            s.set_c(co);
            s.set_nz(r);
            r
        };
        let res = match opc {
            0 | 8 => logic(self, a & b),
            1 => logic(self, a ^ b),
            2 => shift(self, bus, 0),
            3 => shift(self, bus, 1),
            4 => shift(self, bus, 2),
            7 => shift(self, bus, 3),
            5 => {
                let r = add_c(a, b, c);
                self.flags_arith(r)
            }
            6 => {
                let r = add_c(a, !b, c);
                self.flags_arith(r)
            }
            9 => {
                let r = add_c(0, !b, true);
                self.flags_arith(r)
            }
            10 => {
                let r = add_c(a, !b, true);
                self.flags_arith(r)
            }
            11 => {
                let r = add_c(a, b, false);
                self.flags_arith(r)
            }
            12 => logic(self, a | b),
            13 => {
                bus.idle(mul_cycles(a));
                logic(self, a.wrapping_mul(b))
            }
            14 => logic(self, a & !b),
            _ => logic(self, !b),
        };
        if !matches!(opc, 8 | 10 | 11) {
            self.regs[rd] = res;
        }
    }

    /// Format 5: ADD/CMP/MOV with high registers, and BX.
    pub(super) fn t_hi_reg(&mut self, op: u32) {
        let rd = ((op & 7) | ((op >> 4) & 8)) as usize;
        let rs = ((op >> 3) & 0xF) as usize;
        let a = self.regs[rd];
        let b = self.regs[rs];
        match (op >> 8) & 3 {
            0 => self.hi_write(rd, a.wrapping_add(b)),
            1 => {
                let r = add_c(a, !b, true);
                self.flags_arith(r);
            }
            2 => self.hi_write(rd, b),
            _ => {
                if b & 1 != 0 {
                    self.cpsr |= FLAG_T;
                } else {
                    self.cpsr &= !FLAG_T;
                }
                self.write_pc(b);
            }
        }
    }

    fn hi_write(&mut self, rd: usize, v: u32) {
        if rd == 15 {
            self.write_pc(v);
        } else {
            self.regs[rd] = v;
        }
    }
}
