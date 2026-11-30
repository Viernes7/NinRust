//! ED prefixed instructions (block instructions live in `ops_block`).

use super::alu;
use super::flags::*;
use super::{Z80, Z80Bus};

impl Z80 {
    pub(super) fn exec_ed<B: Z80Bus>(&mut self, bus: &mut B) {
        let op = self.fetch_op(bus);
        let y = (op >> 3) & 7;
        let z = op & 7;
        match op >> 6 {
            1 => self.exec_ed_x1(bus, y, z),
            2 if y >= 4 && z < 4 => self.exec_block(bus, y, z),
            _ => {}
        }
    }

    fn exec_ed_x1<B: Z80Bus>(&mut self, bus: &mut B, y: u8, z: u8) {
        let p = y >> 1;
        let q = y & 1;
        match z {
            0 => {
                let port = self.regs.bc();
                self.t += 4;
                let v = bus.port_in(port);
                self.regs.wz = port.wrapping_add(1);
                if y != 6 {
                    self.wr_plain(y, v);
                }
                self.set_f((self.regs.f & C) | szxyp(v));
            }
            1 => {
                let port = self.regs.bc();
                let v = if y == 6 { 0 } else { self.rd_plain(y) };
                self.t += 4;
                bus.port_out(port, v);
                self.regs.wz = port.wrapping_add(1);
            }
            2 => {
                self.t += 7;
                let hl = self.regs.hl();
                self.regs.wz = hl.wrapping_add(1);
                let v = self.rp(p);
                let c = self.regs.f & C;
                let (r, f) = if q == 0 {
                    alu::sbc16(hl, v, c)
                } else {
                    alu::adc16(hl, v, c)
                };
                self.regs.set_hl(r);
                self.set_f(f);
            }
            3 => {
                let nn = self.fetch16(bus);
                self.regs.wz = nn.wrapping_add(1);
                if q == 0 {
                    let v = self.rp(p);
                    self.wr16(bus, nn, v);
                } else {
                    let v = self.rd16(bus, nn);
                    self.set_rp(p, v);
                }
            }
            4 => {
                let (r, f) = alu::sub8(0, self.regs.a, 0);
                self.regs.a = r;
                self.set_f(f);
            }
            5 => {
                let pc = self.pop16(bus);
                self.regs.pc = pc;
                self.regs.wz = pc;
                self.regs.iff1 = self.regs.iff2;
            }
            6 => {
                self.regs.im = match y & 3 {
                    2 => 1,
                    3 => 2,
                    _ => 0,
                };
            }
            _ => self.exec_ed_misc(bus, y),
        }
    }

    fn exec_ed_misc<B: Z80Bus>(&mut self, bus: &mut B, y: u8) {
        let a = self.regs.a;
        match y {
            0 => {
                self.t += 1;
                self.regs.i = a;
            }
            1 => {
                self.t += 1;
                self.regs.r = a;
            }
            2 | 3 => {
                self.t += 1;
                let v = if y == 2 { self.regs.i } else { self.regs.r };
                self.regs.a = v;
                let mut f = (self.regs.f & C) | sz(v) | (v & XY);
                if self.regs.iff2 {
                    f |= P;
                }
                self.set_f(f);
            }
            4 | 5 => {
                let hl = self.regs.hl();
                let v = self.rd8(bus, hl);
                self.t += 4;
                let (na, nv) = if y == 4 {
                    ((a & 0xF0) | (v & 0x0F), (a << 4) | (v >> 4))
                } else {
                    ((a & 0xF0) | (v >> 4), (v << 4) | (a & 0x0F))
                };
                self.wr8(bus, hl, nv);
                self.regs.a = na;
                self.regs.wz = hl.wrapping_add(1);
                self.set_f((self.regs.f & C) | szxyp(na));
            }
            _ => {}
        }
    }
}
