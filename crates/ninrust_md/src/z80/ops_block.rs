//! Block transfer, search and I/O instructions (LDI/CPI/INI/OUTI families).

use super::flags::*;
use super::{Z80, Z80Bus};

impl Z80 {
    /// `y` = 4..=7 (increment, decrement, repeat+, repeat-), `z` = 0..=3.
    pub(super) fn exec_block<B: Z80Bus>(&mut self, bus: &mut B, y: u8, z: u8) {
        let inc = y & 1 == 0;
        let repeat = y >= 6;
        let again = match z {
            0 => self.block_ld(bus, inc),
            1 => self.block_cp(bus, inc),
            2 => self.block_in(bus, inc),
            _ => self.block_out(bus, inc),
        };
        if repeat && again {
            self.t += 5;
            self.regs.pc = self.regs.pc.wrapping_sub(2);
            self.regs.wz = self.regs.pc.wrapping_add(1);
            let hi = (self.regs.pc >> 8) as u8;
            self.set_f((self.regs.f & !XY) | (hi & XY));
        }
    }

    fn step_hl(&mut self, inc: bool) {
        let hl = self.regs.hl();
        self.regs.set_hl(if inc {
            hl.wrapping_add(1)
        } else {
            hl.wrapping_sub(1)
        });
    }

    fn block_ld<B: Z80Bus>(&mut self, bus: &mut B, inc: bool) -> bool {
        let hl = self.regs.hl();
        let de = self.regs.de();
        let v = self.rd8(bus, hl);
        self.wr8(bus, de, v);
        self.t += 2;
        self.step_hl(inc);
        self.regs.set_de(if inc {
            de.wrapping_add(1)
        } else {
            de.wrapping_sub(1)
        });
        let bc = self.regs.bc().wrapping_sub(1);
        self.regs.set_bc(bc);
        let n = v.wrapping_add(self.regs.a);
        let mut f = self.regs.f & (S | Z | C);
        if n & 0x08 != 0 {
            f |= X;
        }
        if n & 0x02 != 0 {
            f |= Y;
        }
        if bc != 0 {
            f |= P;
        }
        self.set_f(f);
        bc != 0
    }

    fn block_cp<B: Z80Bus>(&mut self, bus: &mut B, inc: bool) -> bool {
        let hl = self.regs.hl();
        let v = self.rd8(bus, hl);
        self.t += 5;
        let a = self.regs.a;
        let r = a.wrapping_sub(v);
        let h = (a ^ v ^ r) & H;
        self.step_hl(inc);
        self.regs.wz = if inc {
            self.regs.wz.wrapping_add(1)
        } else {
            self.regs.wz.wrapping_sub(1)
        };
        let bc = self.regs.bc().wrapping_sub(1);
        self.regs.set_bc(bc);
        let n = r.wrapping_sub(u8::from(h != 0));
        let mut f = (self.regs.f & C) | N | sz(r) | h;
        if n & 0x02 != 0 {
            f |= Y;
        }
        if n & 0x08 != 0 {
            f |= X;
        }
        if bc != 0 {
            f |= P;
        }
        self.set_f(f);
        bc != 0 && r != 0
    }

    /// Flags shared by the I/O block instructions.
    fn block_io_flags(&mut self, v: u8, k: u16) {
        let b = self.regs.b;
        let mut f = szxyp_no_p(b);
        if v & 0x80 != 0 {
            f |= N;
        }
        if k > 0xFF {
            f |= H | C;
        }
        f |= PARITY[((k as u8 & 7) ^ b) as usize];
        self.set_f(f);
    }

    fn block_in<B: Z80Bus>(&mut self, bus: &mut B, inc: bool) -> bool {
        self.t += 1;
        let bc = self.regs.bc();
        self.t += 4;
        let v = bus.port_in(bc);
        let hl = self.regs.hl();
        self.wr8(bus, hl, v);
        self.regs.wz = if inc {
            bc.wrapping_add(1)
        } else {
            bc.wrapping_sub(1)
        };
        self.regs.b = self.regs.b.wrapping_sub(1);
        self.step_hl(inc);
        let c = if inc {
            self.regs.c.wrapping_add(1)
        } else {
            self.regs.c.wrapping_sub(1)
        };
        self.block_io_flags(v, u16::from(v) + u16::from(c));
        self.regs.b != 0
    }

    fn block_out<B: Z80Bus>(&mut self, bus: &mut B, inc: bool) -> bool {
        self.t += 1;
        let hl = self.regs.hl();
        let v = self.rd8(bus, hl);
        self.regs.b = self.regs.b.wrapping_sub(1);
        let bc = self.regs.bc();
        self.t += 4;
        bus.port_out(bc, v);
        self.regs.wz = if inc {
            bc.wrapping_add(1)
        } else {
            bc.wrapping_sub(1)
        };
        self.step_hl(inc);
        let l = self.regs.l;
        self.block_io_flags(v, u16::from(v) + u16::from(l));
        self.regs.b != 0
    }
}

/// Sign, zero, X and Y flags of a byte (no parity).
fn szxyp_no_p(v: u8) -> u8 {
    sz(v) | (v & XY)
}
