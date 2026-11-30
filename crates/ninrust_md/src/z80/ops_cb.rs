//! CB, DDCB and FDCB prefixed instructions.

use super::alu;
use super::flags::*;
use super::{Z80, Z80Bus};

impl Z80 {
    pub(super) fn exec_cb<B: Z80Bus>(&mut self, bus: &mut B) {
        if self.pfx != 0 {
            let d = self.fetch8(bus) as i8;
            let op = self.fetch8(bus);
            self.t += 2;
            let ea = self.hl_idx().wrapping_add_signed(i16::from(d));
            self.regs.wz = ea;
            let v = self.rd8(bus, ea);
            self.cb_apply(bus, op, v, Some(ea));
        } else {
            let op = self.fetch_op(bus);
            if op & 7 == 6 {
                let ea = self.regs.hl();
                let v = self.rd8(bus, ea);
                self.cb_apply(bus, op, v, Some(ea));
            } else {
                let v = self.rd_plain(op & 7);
                self.cb_apply(bus, op, v, None);
            }
        }
    }

    fn cb_apply<B: Z80Bus>(&mut self, bus: &mut B, op: u8, v: u8, mem: Option<u16>) {
        let y = (op >> 3) & 7;
        let z = op & 7;
        if mem.is_some() {
            self.t += 1;
        }
        let res = match op >> 6 {
            0 => {
                let (r, f) = alu::rot(y, v, self.regs.f);
                self.set_f(f);
                r
            }
            1 => {
                let xy_src = if mem.is_some() {
                    (self.regs.wz >> 8) as u8
                } else {
                    v
                };
                let bit = v & (1 << y);
                let mut f = (self.regs.f & C) | H | (xy_src & XY);
                if bit == 0 {
                    f |= Z | P;
                } else if y == 7 {
                    f |= S;
                }
                self.set_f(f);
                return;
            }
            2 => v & !(1 << y),
            _ => v | (1 << y),
        };
        match mem {
            Some(ea) => {
                self.wr8(bus, ea, res);
                if self.pfx != 0 && z != 6 {
                    self.wr_plain(z, res);
                }
            }
            None => self.wr_plain(z, res),
        }
    }
}
