//! Opcode decoding by x/y/z/p/q fields.

use super::{Cpu, CpuBus};

impl Cpu {
    /// Executes base opcode `op` (already fetched).
    pub(super) fn execute<B: CpuBus>(&mut self, bus: &mut B, op: u8) {
        let y = (op >> 3) & 7;
        let z = op & 7;
        let p = y >> 1;
        match op >> 6 {
            0 => self.execute_x0(bus, y, z, p),
            1 => {
                if op == 0x76 {
                    self.halt(bus);
                } else {
                    let v = self.read_r8(bus, z);
                    self.write_r8(bus, y, v);
                }
            }
            2 => {
                let v = self.read_r8(bus, z);
                self.alu(y, v);
            }
            _ => self.execute_x3(bus, y, z, p),
        }
    }

    fn execute_x0<B: CpuBus>(&mut self, bus: &mut B, y: u8, z: u8, p: u8) {
        let q = y & 1;
        match z {
            0 => match y {
                0 => {}
                1 => self.ld_nn_sp(bus),
                2 => self.stop(bus),
                3 => self.jr(bus, true),
                _ => {
                    let c = self.cond(y & 3);
                    self.jr(bus, c);
                }
            },
            1 => {
                if q == 0 {
                    let v = self.fetch16(bus);
                    self.set_rr(p, v);
                } else {
                    let v = self.rr(p);
                    self.add_hl(v);
                    bus.tick();
                }
            }
            2 => self.ld_indirect(bus, y),
            3 => {
                bus.tick();
                let v = self.rr(p);
                let r = if q == 0 {
                    v.wrapping_add(1)
                } else {
                    v.wrapping_sub(1)
                };
                self.set_rr(p, r);
            }
            4 => {
                let v = self.read_r8(bus, y);
                let r = self.inc8(v);
                self.write_r8(bus, y, r);
            }
            5 => {
                let v = self.read_r8(bus, y);
                let r = self.dec8(v);
                self.write_r8(bus, y, r);
            }
            6 => {
                let v = self.fetch8(bus);
                self.write_r8(bus, y, v);
            }
            _ => self.acc_op(y),
        }
    }

    fn execute_x3<B: CpuBus>(&mut self, bus: &mut B, y: u8, z: u8, p: u8) {
        let q = y & 1;
        match z {
            0 => match y {
                0..=3 => self.ret_cc(bus, y),
                4 | 6 => self.ld_io_abs(bus, y),
                5 => {
                    let e = self.fetch8(bus);
                    let r = self.sp_plus_e(e);
                    bus.tick();
                    bus.tick();
                    self.regs.sp = r;
                }
                _ => {
                    let e = self.fetch8(bus);
                    let r = self.sp_plus_e(e);
                    bus.tick();
                    self.regs.set_hl(r);
                }
            },
            1 => match (q, p) {
                (0, _) => self.pop_rr(bus, p),
                (_, 0) => self.ret(bus),
                (_, 1) => {
                    self.ret(bus);
                    self.ime = true;
                    self.ime_pending = false;
                }
                (_, 2) => self.regs.pc = self.regs.hl(),
                _ => {
                    bus.tick();
                    self.regs.sp = self.regs.hl();
                }
            },
            2 => match y {
                0..=3 => self.jp(bus, y),
                _ => self.ld_io_ind(bus, y),
            },
            3 => match y {
                0 => self.jp_always(bus),
                1 => {
                    let op = self.fetch8(bus);
                    self.execute_cb(bus, op);
                }
                6 => {
                    self.ime = false;
                    self.ime_pending = false;
                }
                7 => self.ime_pending = true,
                _ => self.lock(),
            },
            4 => match y {
                0..=3 => self.call(bus, y),
                _ => self.lock(),
            },
            5 => {
                if q == 0 {
                    self.push_rr(bus, p);
                } else if p == 0 {
                    self.call_always(bus);
                } else {
                    self.lock();
                }
            }
            6 => {
                let v = self.fetch8(bus);
                self.alu(y, v);
            }
            _ => self.rst(bus, y),
        }
    }

    /// Executes a CB-prefixed opcode (prefix already consumed).
    fn execute_cb<B: CpuBus>(&mut self, bus: &mut B, op: u8) {
        let y = (op >> 3) & 7;
        let z = op & 7;
        let v = self.read_r8(bus, z);
        match op >> 6 {
            0 => {
                let r = self.rot(y, v);
                self.write_r8(bus, z, r);
            }
            1 => self.bit(y, v),
            2 => self.write_r8(bus, z, v & !(1 << y)),
            _ => self.write_r8(bus, z, v | (1 << y)),
        }
    }
}
