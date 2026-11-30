//! Unprefixed (and DD/FD-modified) instruction set.

use super::alu;
use super::flags::*;
use super::{Z80, Z80Bus};

impl Z80 {
    pub(super) fn exec_main<B: Z80Bus>(&mut self, bus: &mut B, op: u8) {
        let y = (op >> 3) & 7;
        let z = op & 7;
        match op >> 6 {
            0 => self.exec_x0(bus, y, z),
            1 => self.exec_ld_rr(bus, y, z),
            2 => {
                let v = self.read_operand(bus, z);
                self.alu_op(y, v);
            }
            _ => self.exec_x3(bus, y, z),
        }
    }

    fn read_operand<B: Z80Bus>(&mut self, bus: &mut B, z: u8) -> u8 {
        if z == 6 {
            let ea = self.mem_ea(bus, 5);
            self.rd8(bus, ea)
        } else {
            self.rd_r(z)
        }
    }

    pub(super) fn alu_op(&mut self, kind: u8, v: u8) {
        let a = self.regs.a;
        let c = self.regs.f & C;
        let (r, f) = match kind {
            0 => alu::add8(a, v, 0),
            1 => alu::add8(a, v, c),
            2 => alu::sub8(a, v, 0),
            3 => alu::sub8(a, v, c),
            4 => alu::and8(a, v),
            5 => alu::xor8(a, v),
            6 => alu::or8(a, v),
            _ => (a, alu::cp8(a, v)),
        };
        self.regs.a = r;
        self.set_f(f);
    }

    fn exec_ld_rr<B: Z80Bus>(&mut self, bus: &mut B, y: u8, z: u8) {
        if y == 6 && z == 6 {
            self.regs.halted = true;
        } else if z == 6 {
            let ea = self.mem_ea(bus, 5);
            let v = self.rd8(bus, ea);
            self.wr_plain(y, v);
        } else if y == 6 {
            let ea = self.mem_ea(bus, 5);
            let v = self.rd_plain(z);
            self.wr8(bus, ea, v);
        } else {
            let v = self.rd_r(z);
            self.wr_r(y, v);
        }
    }

    fn jump_rel<B: Z80Bus>(&mut self, bus: &mut B, take: bool) {
        let d = self.fetch8(bus) as i8;
        if take {
            self.t += 5;
            self.regs.pc = self.regs.pc.wrapping_add_signed(i16::from(d));
            self.regs.wz = self.regs.pc;
        }
    }

    fn exec_x0<B: Z80Bus>(&mut self, bus: &mut B, y: u8, z: u8) {
        let p = y >> 1;
        let q = y & 1;
        match z {
            0 => match y {
                0 => {}
                1 => {
                    let af = self.regs.af();
                    let af2 = std::mem::replace(&mut self.regs.af2, af);
                    self.regs.set_af(af2);
                }
                2 => {
                    self.t += 1;
                    self.regs.b = self.regs.b.wrapping_sub(1);
                    let take = self.regs.b != 0;
                    self.jump_rel(bus, take);
                }
                3 => self.jump_rel(bus, true),
                _ => {
                    let take = self.cond(y - 4);
                    self.jump_rel(bus, take);
                }
            },
            1 => {
                if q == 0 {
                    let nn = self.fetch16(bus);
                    self.set_rp(p, nn);
                } else {
                    self.t += 7;
                    let hl = self.hl_idx();
                    self.regs.wz = hl.wrapping_add(1);
                    let (r, f) = alu::add16(hl, self.rp(p), self.regs.f);
                    self.set_hl_idx(r);
                    self.set_f(f);
                }
            }
            2 => self.exec_ld_indirect(bus, p, q),
            3 => {
                self.t += 2;
                let v = if q == 0 {
                    self.rp(p).wrapping_add(1)
                } else {
                    self.rp(p).wrapping_sub(1)
                };
                self.set_rp(p, v);
            }
            4 | 5 => {
                let dec = z == 5;
                let ea = if y == 6 {
                    Some(self.mem_ea(bus, 5))
                } else {
                    None
                };
                let v = match ea {
                    Some(a) => {
                        let v = self.rd8(bus, a);
                        self.t += 1;
                        v
                    }
                    None => self.rd_r(y),
                };
                let (r, f) = if dec {
                    alu::dec8(v, self.regs.f)
                } else {
                    alu::inc8(v, self.regs.f)
                };
                match ea {
                    Some(a) => self.wr8(bus, a, r),
                    None => self.wr_r(y, r),
                }
                self.set_f(f);
            }
            6 => {
                if y == 6 {
                    let ea = self.mem_ea(bus, 0);
                    let n = self.fetch8(bus);
                    if self.pfx != 0 {
                        self.t += 2;
                    }
                    self.wr8(bus, ea, n);
                } else {
                    let n = self.fetch8(bus);
                    self.wr_r(y, n);
                }
            }
            _ => self.exec_accum_ops(y),
        }
    }

    fn exec_ld_indirect<B: Z80Bus>(&mut self, bus: &mut B, p: u8, q: u8) {
        let a = self.regs.a;
        match (p, q) {
            (0 | 1, _) => {
                let addr = self.rp(p);
                self.regs.wz = addr.wrapping_add(1);
                if q == 0 {
                    self.wr8(bus, addr, a);
                    self.regs.wz = (addr.wrapping_add(1) & 0xFF) | (u16::from(a) << 8);
                } else {
                    self.regs.a = self.rd8(bus, addr);
                }
            }
            (2, _) => {
                let nn = self.fetch16(bus);
                self.regs.wz = nn.wrapping_add(1);
                if q == 0 {
                    let hl = self.hl_idx();
                    self.wr16(bus, nn, hl);
                } else {
                    let v = self.rd16(bus, nn);
                    self.set_hl_idx(v);
                }
            }
            _ => {
                let nn = self.fetch16(bus);
                self.regs.wz = nn.wrapping_add(1);
                if q == 0 {
                    self.wr8(bus, nn, a);
                    self.regs.wz = (nn.wrapping_add(1) & 0xFF) | (u16::from(a) << 8);
                } else {
                    self.regs.a = self.rd8(bus, nn);
                }
            }
        }
    }

    /// RLCA RRCA RLA RRA DAA CPL SCF CCF.
    fn exec_accum_ops(&mut self, y: u8) {
        let a = self.regs.a;
        let f = self.regs.f;
        match y {
            0..=3 => {
                let (r, nf) = alu::rot(y, a, f);
                self.regs.a = r;
                self.set_f((f & (S | Z | P)) | (nf & (XY | C)));
            }
            4 => {
                let (r, nf) = alu::daa(a, f);
                self.regs.a = r;
                self.set_f(nf);
            }
            5 => {
                let r = !a;
                self.regs.a = r;
                self.set_f((f & (S | Z | P | C)) | H | N | (r & XY));
            }
            _ => {
                let xy = ((self.prev_q ^ f) | a) & XY;
                let base = f & (S | Z | P);
                if y == 6 {
                    self.set_f(base | xy | C);
                } else {
                    let h = if f & C != 0 { H } else { 0 };
                    self.set_f(base | xy | h | (!f & C));
                }
            }
        }
    }

    fn exec_x3<B: Z80Bus>(&mut self, bus: &mut B, y: u8, z: u8) {
        let p = y >> 1;
        let q = y & 1;
        match z {
            0 => {
                self.t += 1;
                if self.cond(y) {
                    let pc = self.pop16(bus);
                    self.regs.pc = pc;
                    self.regs.wz = pc;
                }
            }
            1 => {
                if q == 0 {
                    let v = self.pop16(bus);
                    self.set_rp2(p, v);
                } else {
                    match p {
                        0 => {
                            let pc = self.pop16(bus);
                            self.regs.pc = pc;
                            self.regs.wz = pc;
                        }
                        1 => self.exx(),
                        2 => self.regs.pc = self.hl_idx(),
                        _ => {
                            self.t += 2;
                            self.regs.sp = self.hl_idx();
                        }
                    }
                }
            }
            2 => {
                let nn = self.fetch16(bus);
                self.regs.wz = nn;
                if self.cond(y) {
                    self.regs.pc = nn;
                }
            }
            3 => self.exec_x3_z3(bus, y),
            4 => {
                let nn = self.fetch16(bus);
                self.regs.wz = nn;
                if self.cond(y) {
                    self.t += 1;
                    let pc = self.regs.pc;
                    self.push16(bus, pc);
                    self.regs.pc = nn;
                }
            }
            5 => {
                if q == 0 {
                    self.t += 1;
                    let v = self.rp2(p);
                    self.push16(bus, v);
                } else {
                    let nn = self.fetch16(bus);
                    self.regs.wz = nn;
                    self.t += 1;
                    let pc = self.regs.pc;
                    self.push16(bus, pc);
                    self.regs.pc = nn;
                }
            }
            6 => {
                let n = self.fetch8(bus);
                self.alu_op(y, n);
            }
            _ => {
                self.t += 1;
                let pc = self.regs.pc;
                self.push16(bus, pc);
                self.regs.pc = u16::from(y) * 8;
                self.regs.wz = self.regs.pc;
            }
        }
    }

    fn exx(&mut self) {
        let r = &mut self.regs;
        let (bc, de, hl) = (r.bc(), r.de(), r.hl());
        let (bc2, de2, hl2) = (r.bc2, r.de2, r.hl2);
        r.set_bc(bc2);
        r.set_de(de2);
        r.set_hl(hl2);
        r.bc2 = bc;
        r.de2 = de;
        r.hl2 = hl;
    }

    fn exec_x3_z3<B: Z80Bus>(&mut self, bus: &mut B, y: u8) {
        match y {
            0 => {
                let nn = self.fetch16(bus);
                self.regs.pc = nn;
                self.regs.wz = nn;
            }
            1 => self.exec_cb(bus),
            2 => {
                let n = self.fetch8(bus);
                let a = self.regs.a;
                self.t += 4;
                bus.port_out(u16::from_be_bytes([a, n]), a);
                self.regs.wz = (u16::from(a) << 8) | u16::from(n.wrapping_add(1));
            }
            3 => {
                let n = self.fetch8(bus);
                let a = self.regs.a;
                self.t += 4;
                let port = u16::from_be_bytes([a, n]);
                self.regs.wz = port.wrapping_add(1);
                self.regs.a = bus.port_in(port);
            }
            4 => {
                let sp = self.regs.sp;
                let lo = self.rd8(bus, sp);
                let hi = self.rd8(bus, sp.wrapping_add(1));
                self.t += 1;
                let [hl_hi, hl_lo] = self.hl_idx().to_be_bytes();
                self.wr8(bus, sp.wrapping_add(1), hl_hi);
                self.wr8(bus, sp, hl_lo);
                self.t += 2;
                let v = u16::from_le_bytes([lo, hi]);
                self.set_hl_idx(v);
                self.regs.wz = v;
            }
            5 => {
                let (de, hl) = (self.regs.de(), self.regs.hl());
                self.regs.set_de(hl);
                self.regs.set_hl(de);
            }
            6 => {
                self.regs.iff1 = false;
                self.regs.iff2 = false;
            }
            _ => {
                self.regs.iff1 = true;
                self.regs.iff2 = true;
                self.regs.ei_delay = true;
            }
        }
    }
}
