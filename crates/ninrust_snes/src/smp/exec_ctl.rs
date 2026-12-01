//! Control flow, stack and flag instructions.

use super::flags::*;
use super::{Smp, SmpBus};

impl Smp {
    /// Takes a relative jump (two internal cycles).
    fn jump_rel<B: SmpBus>(&mut self, b: &mut B, rel: u8) {
        self.idl(b);
        self.idl(b);
        self.regs.pc = self.regs.pc.wrapping_add(rel as i8 as i16 as u16);
    }

    /// Fetches the displacement and jumps if `cond` holds.
    fn branch<B: SmpBus>(&mut self, b: &mut B, cond: bool) {
        let rel = self.fetch(b);
        if cond {
            self.jump_rel(b, rel);
        }
    }

    fn push_pc<B: SmpBus>(&mut self, b: &mut B) {
        self.push(b, (self.regs.pc >> 8) as u8);
        self.push(b, self.regs.pc as u8);
    }

    fn read_vector<B: SmpBus>(&mut self, b: &mut B, addr: u16) {
        let lo = self.rd(b, addr) as u16;
        let hi = self.rd(b, addr.wrapping_add(1)) as u16;
        self.regs.pc = lo | (hi << 8);
    }

    pub(super) fn exec_ctl<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        match op {
            0x00 => self.idl(b),
            _ if op & 0x1F == 0x10 => {
                let f = [N, N, V, V, C, C, Z, Z][(op >> 5) as usize];
                let want = op & 0x20 != 0;
                self.branch(b, self.flag(f) == want);
            }
            0x2F => self.branch(b, true),
            _ if op & 0x0F == 1 => {
                self.idl(b);
                self.idl(b);
                self.push_pc(b);
                self.idl(b);
                self.read_vector(b, 0xFFDE - 2 * (op >> 4) as u16);
            }
            _ if op & 0x0F == 2 => {
                let bit = op >> 5;
                let d = self.fetch(b);
                let a = self.dp(d);
                let v = self.rd(b, a);
                let r = if op & 0x10 == 0 {
                    v | (1 << bit)
                } else {
                    v & !(1 << bit)
                };
                self.wr(b, a, r);
            }
            _ if op & 0x0F == 3 => {
                let bit = op >> 5;
                let d = self.fetch(b);
                let v = self.rd(b, self.dp(d));
                self.idl(b);
                self.branch(b, ((v >> bit) & 1 != 0) == (op & 0x10 == 0));
            }
            0x2E | 0xDE => {
                let d = self.fetch(b);
                if op == 0xDE {
                    self.idl(b);
                }
                let off = if op == 0xDE {
                    d.wrapping_add(self.regs.x)
                } else {
                    d
                };
                let v = self.rd(b, self.dp(off));
                self.idl(b);
                self.branch(b, self.regs.a != v);
            }
            0x6E => {
                let d = self.fetch(b);
                let a = self.dp(d);
                let v = self.rd(b, a).wrapping_sub(1);
                self.wr(b, a, v);
                self.branch(b, v != 0);
            }
            0xFE => {
                let rel = self.fetch(b);
                self.idl(b);
                self.idl(b);
                self.regs.y = self.regs.y.wrapping_sub(1);
                if self.regs.y != 0 {
                    self.jump_rel(b, rel);
                }
            }
            0x5F => self.regs.pc = self.fetch16(b),
            0x1F => {
                let a = self.fetch16(b);
                self.idl(b);
                self.read_vector(b, a.wrapping_add(self.regs.x as u16));
            }
            0x3F => {
                let a = self.fetch16(b);
                self.idl(b);
                self.push_pc(b);
                self.idl(b);
                self.idl(b);
                self.regs.pc = a;
            }
            0x4F => {
                let n = self.fetch(b);
                self.idl(b);
                self.push_pc(b);
                self.idl(b);
                self.regs.pc = 0xFF00 | n as u16;
            }
            0x6F | 0x7F => {
                self.idl(b);
                self.idl(b);
                if op == 0x7F {
                    self.regs.psw = self.pop(b);
                }
                let lo = self.pop(b) as u16;
                let hi = self.pop(b) as u16;
                self.regs.pc = lo | (hi << 8);
            }
            0x0F => {
                self.idl(b);
                self.push_pc(b);
                self.push(b, self.regs.psw);
                self.idl(b);
                self.set_flag(B, true);
                self.set_flag(I, false);
                self.read_vector(b, 0xFFDE);
            }
            0x0D | 0x2D | 0x4D | 0x6D => {
                self.idl(b);
                let v = match op {
                    0x0D => self.regs.psw,
                    0x2D => self.regs.a,
                    0x4D => self.regs.x,
                    _ => self.regs.y,
                };
                self.push(b, v);
                self.idl(b);
            }
            0x8E | 0xAE | 0xCE | 0xEE => {
                self.idl(b);
                self.idl(b);
                let v = self.pop(b);
                match op {
                    0x8E => self.regs.psw = v,
                    0xAE => self.regs.a = v,
                    0xCE => self.regs.x = v,
                    _ => self.regs.y = v,
                }
            }
            0x20 | 0x40 | 0x60 | 0x80 | 0xE0 => {
                self.idl(b);
                match op {
                    0x20 => self.set_flag(P, false),
                    0x40 => self.set_flag(P, true),
                    0x60 => self.set_flag(C, false),
                    0x80 => self.set_flag(C, true),
                    _ => {
                        self.set_flag(V, false);
                        self.set_flag(H, false);
                    }
                }
            }
            0xA0 | 0xC0 | 0xED => {
                self.idl(b);
                self.idl(b);
                match op {
                    0xA0 => self.set_flag(I, true),
                    0xC0 => self.set_flag(I, false),
                    _ => self.set_flag(C, !self.flag(C)),
                }
            }
            0xEF | 0xFF => {
                // The reference trace shows three read+wait pairs after the opcode fetch.
                for _ in 0..6 {
                    self.idl(b);
                }
                self.halted = true;
            }
            _ => self.exec_misc(b, op),
        }
    }
}
