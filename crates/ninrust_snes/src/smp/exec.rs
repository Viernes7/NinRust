//! Opcode dispatch, addressing modes and the load/store/ALU instruction groups.

use super::{Smp, SmpBus};

/// Addressing modes of the data-access instructions.
#[derive(Clone, Copy)]
pub(super) enum Mode {
    Dp,
    DpX,
    DpY,
    Abs,
    AbsX,
    AbsY,
    IndX,
    IndY,
    XInd,
}

impl Smp {
    /// Runs the addressing cycles (after the opcode fetch) and returns the effective address.
    pub(super) fn addr<B: SmpBus>(&mut self, b: &mut B, m: Mode) -> u16 {
        match m {
            Mode::Dp => {
                let d = self.fetch(b);
                self.dp(d)
            }
            Mode::DpX | Mode::DpY => {
                let d = self.fetch(b);
                self.idl(b);
                let i = if matches!(m, Mode::DpX) {
                    self.regs.x
                } else {
                    self.regs.y
                };
                self.dp(d.wrapping_add(i))
            }
            Mode::Abs => self.fetch16(b),
            Mode::AbsX | Mode::AbsY => {
                let a = self.fetch16(b);
                self.idl(b);
                let i = if matches!(m, Mode::AbsX) {
                    self.regs.x
                } else {
                    self.regs.y
                };
                a.wrapping_add(i as u16)
            }
            Mode::IndX => {
                let d = self.fetch(b);
                self.idl(b);
                self.pointer(b, d.wrapping_add(self.regs.x))
            }
            Mode::IndY => {
                let d = self.fetch(b);
                self.idl(b);
                self.pointer(b, d).wrapping_add(self.regs.y as u16)
            }
            Mode::XInd => {
                self.idl(b);
                self.dp(self.regs.x)
            }
        }
    }

    /// Reads a 16-bit pointer from the direct page (the high byte wraps inside the page).
    fn pointer<B: SmpBus>(&mut self, b: &mut B, d: u8) -> u16 {
        let lo = self.rd(b, self.dp(d)) as u16;
        let hi = self.rd(b, self.dp(d.wrapping_add(1))) as u16;
        lo | (hi << 8)
    }

    fn load<B: SmpBus>(&mut self, b: &mut B, m: Mode) -> u8 {
        let a = self.addr(b, m);
        self.rd(b, a)
    }

    /// Stores do a dummy read of the destination before writing.
    fn store<B: SmpBus>(&mut self, b: &mut B, m: Mode, v: u8) {
        let a = self.addr(b, m);
        self.rd(b, a);
        self.wr(b, a, v);
    }

    pub(super) fn execute<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        if op < 0xC0 {
            match op & 0x1F {
                0x04..=0x08 | 0x14..=0x17 => return self.alu_a(b, op),
                0x09 | 0x18 | 0x19 => return self.alu_mem(b, op),
                0x0B | 0x0C | 0x1B | 0x1C => return self.rmw(b, op),
                _ => {}
            }
        }
        if !self.exec_mov(b, op) {
            self.exec_ctl(b, op);
        }
    }

    /// `op A,src` for OR, AND, EOR, CMP, ADC and SBC.
    fn alu_a<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        let v = match op & 0x1F {
            0x08 => self.fetch(b),
            0x04 => self.load(b, Mode::Dp),
            0x05 => self.load(b, Mode::Abs),
            0x06 => self.load(b, Mode::XInd),
            0x07 => self.load(b, Mode::IndX),
            0x14 => self.load(b, Mode::DpX),
            0x15 => self.load(b, Mode::AbsX),
            0x16 => self.load(b, Mode::AbsY),
            _ => self.load(b, Mode::IndY),
        };
        let kind = op >> 5;
        let r = self.alu8(kind, self.regs.a, v);
        if kind != 3 {
            self.regs.a = r;
        }
    }

    /// `op dp,dp`, `op dp,#imm` and `op (X),(Y)`.
    fn alu_mem<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        let kind = op >> 5;
        let (addr, src, dst) = match op & 0x1F {
            0x09 => {
                let s = self.fetch(b);
                let sv = self.rd(b, self.dp(s));
                let d = self.fetch_dp(b);
                (d, sv, self.rd(b, d))
            }
            0x18 => {
                let imm = self.fetch(b);
                let d = self.fetch_dp(b);
                (d, imm, self.rd(b, d))
            }
            _ => {
                self.idl(b);
                let sv = self.rd(b, self.dp(self.regs.y));
                let d = self.dp(self.regs.x);
                (d, sv, self.rd(b, d))
            }
        };
        let r = self.alu8(kind, dst, src);
        if kind == 3 {
            self.idl(b);
        } else {
            self.wr(b, addr, r);
        }
    }

    /// ASL/ROL/LSR/ROR/DEC/INC on A, direct page or absolute memory.
    fn rmw<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        let kind = op >> 5;
        let m = match op & 0x1F {
            0x1C => {
                self.idl(b);
                self.regs.a = self.shift(kind, self.regs.a);
                return;
            }
            0x0B => Mode::Dp,
            0x0C => Mode::Abs,
            _ => Mode::DpX,
        };
        let a = self.addr(b, m);
        let v = self.rd(b, a);
        let r = self.shift(kind, v);
        self.wr(b, a, r);
    }

    /// MOV family, index compares and register INC/DEC. Returns false if `op` is not one.
    fn exec_mov<B: SmpBus>(&mut self, b: &mut B, op: u8) -> bool {
        match op {
            0xE8 | 0xCD | 0x8D => {
                let v = self.fetch(b);
                self.set_nz(v);
                match op {
                    0xE8 => self.regs.a = v,
                    0xCD => self.regs.x = v,
                    _ => self.regs.y = v,
                }
            }
            0xE4..=0xE7 | 0xF4..=0xF7 => {
                let m = [
                    Mode::Dp,
                    Mode::Abs,
                    Mode::XInd,
                    Mode::IndX,
                    Mode::DpX,
                    Mode::AbsX,
                    Mode::AbsY,
                    Mode::IndY,
                ];
                let v = self.load(b, m[((op >> 2) & 4 | (op & 3)) as usize]);
                self.set_nz(v);
                self.regs.a = v;
            }
            0xF8 | 0xE9 | 0xF9 => {
                let m = match op {
                    0xF8 => Mode::Dp,
                    0xE9 => Mode::Abs,
                    _ => Mode::DpY,
                };
                self.regs.x = self.load(b, m);
                self.set_nz(self.regs.x);
            }
            0xEB | 0xEC | 0xFB => {
                let m = match op {
                    0xEB => Mode::Dp,
                    0xEC => Mode::Abs,
                    _ => Mode::DpX,
                };
                self.regs.y = self.load(b, m);
                self.set_nz(self.regs.y);
            }
            0xC4..=0xC7 | 0xD4..=0xD7 => {
                let m = [
                    Mode::Dp,
                    Mode::Abs,
                    Mode::XInd,
                    Mode::IndX,
                    Mode::DpX,
                    Mode::AbsX,
                    Mode::AbsY,
                    Mode::IndY,
                ];
                self.store(b, m[((op >> 2) & 4 | (op & 3)) as usize], self.regs.a);
            }
            0xD8 | 0xC9 | 0xD9 => {
                let m = match op {
                    0xD8 => Mode::Dp,
                    0xC9 => Mode::Abs,
                    _ => Mode::DpY,
                };
                self.store(b, m, self.regs.x);
            }
            0xCB | 0xCC | 0xDB => {
                let m = match op {
                    0xCB => Mode::Dp,
                    0xCC => Mode::Abs,
                    _ => Mode::DpX,
                };
                self.store(b, m, self.regs.y);
            }
            0x7D | 0xDD | 0x5D | 0xFD | 0x9D | 0xBD | 0x1D | 0x3D | 0xDC | 0xFC => {
                self.reg_op(b, op)
            }
            0x8F => {
                let imm = self.fetch(b);
                let a = self.fetch_dp(b);
                self.rd(b, a);
                self.wr(b, a, imm);
            }
            0xFA => {
                let s = self.fetch(b);
                let v = self.rd(b, self.dp(s));
                let d = self.fetch_dp(b);
                self.wr(b, d, v);
            }
            0xAF => {
                self.idl(b);
                let a = self.dp(self.regs.x);
                self.wr(b, a, self.regs.a);
                self.regs.x = self.regs.x.wrapping_add(1);
                self.idl(b);
            }
            0xBF => {
                self.idl(b);
                let a = self.dp(self.regs.x);
                self.regs.a = self.rd(b, a);
                self.regs.x = self.regs.x.wrapping_add(1);
                self.set_nz(self.regs.a);
                self.idl(b);
            }
            0xC8 | 0x3E | 0x1E => {
                let v = match op {
                    0xC8 => self.fetch(b),
                    0x3E => self.load(b, Mode::Dp),
                    _ => self.load(b, Mode::Abs),
                };
                self.cmp(self.regs.x, v);
            }
            0xAD | 0x7E | 0x5E => {
                let v = match op {
                    0xAD => self.fetch(b),
                    0x7E => self.load(b, Mode::Dp),
                    _ => self.load(b, Mode::Abs),
                };
                self.cmp(self.regs.y, v);
            }
            _ => return false,
        }
        true
    }

    /// Two-cycle register transfers and INC/DEC of X and Y.
    fn reg_op<B: SmpBus>(&mut self, b: &mut B, op: u8) {
        self.idl(b);
        let r = &mut self.regs;
        let v = match op {
            0x7D => {
                r.a = r.x;
                r.a
            }
            0xDD => {
                r.a = r.y;
                r.a
            }
            0x5D => {
                r.x = r.a;
                r.x
            }
            0xFD => {
                r.y = r.a;
                r.y
            }
            0x9D => {
                r.x = r.sp;
                r.x
            }
            0xBD => {
                r.sp = r.x;
                return;
            }
            0x1D => {
                r.x = r.x.wrapping_sub(1);
                r.x
            }
            0x3D => {
                r.x = r.x.wrapping_add(1);
                r.x
            }
            0xDC => {
                r.y = r.y.wrapping_sub(1);
                r.y
            }
            _ => {
                r.y = r.y.wrapping_add(1);
                r.y
            }
        };
        self.set_nz(v);
    }
}
