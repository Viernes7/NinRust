//! Register access helpers aware of the DD/FD index prefixes.

use super::{Z80, Z80Bus};

impl Z80 {
    /// HL, or IX/IY when an index prefix is active.
    pub(super) fn hl_idx(&self) -> u16 {
        match self.pfx {
            0 => self.regs.hl(),
            0xDD => self.regs.ix,
            _ => self.regs.iy,
        }
    }

    pub(super) fn set_hl_idx(&mut self, v: u16) {
        match self.pfx {
            0 => self.regs.set_hl(v),
            0xDD => self.regs.ix = v,
            _ => self.regs.iy = v,
        }
    }

    /// Register by 3-bit code (B C D E H L - A) with H/L replaced by
    /// IXH/IXL (IYH/IYL) under a prefix. Code 6 must be handled by callers.
    pub(super) fn rd_r(&self, i: u8) -> u8 {
        match i {
            4 if self.pfx != 0 => self.hl_idx().to_be_bytes()[0],
            5 if self.pfx != 0 => self.hl_idx().to_be_bytes()[1],
            _ => self.rd_plain(i),
        }
    }

    pub(super) fn wr_r(&mut self, i: u8, v: u8) {
        match i {
            4 if self.pfx != 0 => {
                let lo = self.hl_idx().to_be_bytes()[1];
                self.set_hl_idx(u16::from_be_bytes([v, lo]));
            }
            5 if self.pfx != 0 => {
                let hi = self.hl_idx().to_be_bytes()[0];
                self.set_hl_idx(u16::from_be_bytes([hi, v]));
            }
            _ => self.wr_plain(i, v),
        }
    }

    /// Register by code ignoring any prefix.
    pub(super) fn rd_plain(&self, i: u8) -> u8 {
        let r = &self.regs;
        match i {
            0 => r.b,
            1 => r.c,
            2 => r.d,
            3 => r.e,
            4 => r.h,
            5 => r.l,
            _ => r.a,
        }
    }

    pub(super) fn wr_plain(&mut self, i: u8, v: u8) {
        let r = &mut self.regs;
        match i {
            0 => r.b = v,
            1 => r.c = v,
            2 => r.d = v,
            3 => r.e = v,
            4 => r.h = v,
            5 => r.l = v,
            _ => r.a = v,
        }
    }

    /// Address of the `(HL)` operand: HL, or `IX+d`/`IY+d` (fetches `d` and
    /// spends `internal` extra T-states) under a prefix.
    pub(super) fn mem_ea<B: Z80Bus>(&mut self, bus: &mut B, internal: u32) -> u16 {
        if self.pfx == 0 {
            return self.regs.hl();
        }
        let d = self.fetch8(bus) as i8;
        self.t += internal;
        let ea = self.hl_idx().wrapping_add_signed(i16::from(d));
        self.regs.wz = ea;
        ea
    }

    /// 16-bit register pair: BC, DE, HL/IX/IY, SP.
    pub(super) fn rp(&self, i: u8) -> u16 {
        match i {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => self.hl_idx(),
            _ => self.regs.sp,
        }
    }

    pub(super) fn set_rp(&mut self, i: u8, v: u16) {
        match i {
            0 => self.regs.set_bc(v),
            1 => self.regs.set_de(v),
            2 => self.set_hl_idx(v),
            _ => self.regs.sp = v,
        }
    }

    /// Pair for PUSH/POP: BC, DE, HL/IX/IY, AF.
    pub(super) fn rp2(&self, i: u8) -> u16 {
        if i == 3 { self.regs.af() } else { self.rp(i) }
    }

    pub(super) fn set_rp2(&mut self, i: u8, v: u16) {
        if i == 3 {
            self.regs.set_af(v);
        } else {
            self.set_rp(i, v);
        }
    }

    /// Condition code test: NZ Z NC C PO PE P M.
    pub(super) fn cond(&self, cc: u8) -> bool {
        use super::flags::{C, P, S, Z};
        let f = self.regs.f;
        match cc {
            0 => f & Z == 0,
            1 => f & Z != 0,
            2 => f & C == 0,
            3 => f & C != 0,
            4 => f & P == 0,
            5 => f & P != 0,
            6 => f & S == 0,
            _ => f & S != 0,
        }
    }
}
