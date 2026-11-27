//! 8/16-bit arithmetic and logic instructions.

use super::Cpu;
use super::registers::{FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

impl Cpu {
    /// ALU operation `op` (ADD ADC SUB SBC AND XOR OR CP) of A with `v`.
    pub(super) fn alu(&mut self, op: u8, v: u8) {
        let carry = self.regs.flag(FLAG_C);
        match op & 7 {
            0 => self.add8(v, false),
            1 => self.add8(v, carry),
            2 => self.sub8(v, false, true),
            3 => self.sub8(v, carry, true),
            4 => {
                self.regs.a &= v;
                self.regs.set_flags(self.regs.a == 0, false, true, false);
            }
            5 => {
                self.regs.a ^= v;
                self.regs.set_flags(self.regs.a == 0, false, false, false);
            }
            6 => {
                self.regs.a |= v;
                self.regs.set_flags(self.regs.a == 0, false, false, false);
            }
            _ => self.sub8(v, false, false),
        }
    }

    fn add8(&mut self, v: u8, carry_in: bool) {
        let a = self.regs.a;
        let c = u8::from(carry_in);
        let r = u16::from(a) + u16::from(v) + u16::from(c);
        let half = (a & 0xF) + (v & 0xF) + c > 0xF;
        self.regs.a = r as u8;
        self.regs.set_flags(r as u8 == 0, false, half, r > 0xFF);
    }

    /// SUB/SBC/CP; `store` is false for CP.
    fn sub8(&mut self, v: u8, carry_in: bool, store: bool) {
        let a = self.regs.a;
        let c = u8::from(carry_in);
        let r = a.wrapping_sub(v).wrapping_sub(c);
        let half = (a & 0xF) < (v & 0xF) + c;
        let carry = u16::from(a) < u16::from(v) + u16::from(c);
        if store {
            self.regs.a = r;
        }
        self.regs.set_flags(r == 0, true, half, carry);
    }

    /// INC on an 8-bit value; C unaffected.
    pub(super) fn inc8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_add(1);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, v & 0xF == 0xF);
        r
    }

    /// DEC on an 8-bit value; C unaffected.
    pub(super) fn dec8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_sub(1);
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, v & 0xF == 0);
        r
    }

    /// Accumulator/flag ops of opcodes 0x07..0x3F: RLCA RRCA RLA RRA DAA CPL SCF CCF.
    pub(super) fn acc_op(&mut self, y: u8) {
        match y & 7 {
            0..=3 => {
                let a = self.regs.a;
                self.regs.a = self.rot(y, a);
                self.regs.set_flag(FLAG_Z, false);
            }
            4 => self.daa(),
            5 => {
                self.regs.a = !self.regs.a;
                self.regs.set_flag(FLAG_N, true);
                self.regs.set_flag(FLAG_H, true);
            }
            6 => {
                self.regs.set_flag(FLAG_N, false);
                self.regs.set_flag(FLAG_H, false);
                self.regs.set_flag(FLAG_C, true);
            }
            _ => {
                let c = self.regs.flag(FLAG_C);
                self.regs.set_flag(FLAG_N, false);
                self.regs.set_flag(FLAG_H, false);
                self.regs.set_flag(FLAG_C, !c);
            }
        }
    }

    fn daa(&mut self) {
        let n = self.regs.flag(FLAG_N);
        let mut carry = self.regs.flag(FLAG_C);
        let a = self.regs.a;
        let mut adj = 0u8;
        if self.regs.flag(FLAG_H) || (!n && a & 0xF > 9) {
            adj |= 0x06;
        }
        if carry || (!n && a > 0x99) {
            adj |= 0x60;
            carry = true;
        }
        let r = if n {
            a.wrapping_sub(adj)
        } else {
            a.wrapping_add(adj)
        };
        self.regs.a = r;
        self.regs.set_flag(FLAG_Z, r == 0);
        self.regs.set_flag(FLAG_H, false);
        self.regs.set_flag(FLAG_C, carry);
    }

    /// ADD HL,rr flags (Z unaffected); the caller adds the extra cycle.
    pub(super) fn add_hl(&mut self, v: u16) {
        let hl = self.regs.hl();
        let r = u32::from(hl) + u32::from(v);
        self.regs.set_flag(FLAG_N, false);
        self.regs
            .set_flag(FLAG_H, (hl & 0x0FFF) + (v & 0x0FFF) > 0x0FFF);
        self.regs.set_flag(FLAG_C, r > 0xFFFF);
        self.regs.set_hl(r as u16);
    }

    /// SP + signed `e`, with H/C from the low-byte unsigned add and Z=N=0.
    pub(super) fn sp_plus_e(&mut self, e: u8) -> u16 {
        let sp = self.regs.sp;
        let r = sp.wrapping_add(e as i8 as u16);
        let half = (sp & 0xF) + (u16::from(e) & 0xF) > 0xF;
        let carry = (sp & 0xFF) + u16::from(e) > 0xFF;
        self.regs.set_flags(false, false, half, carry);
        r
    }
}
