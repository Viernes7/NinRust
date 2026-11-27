//! Stable and semi-stable unofficial opcodes.

use super::bus::CpuBus;
use super::decode::{Mode, Op};
use super::{Cpu, FLAG_C, FLAG_V};

impl Cpu {
    /// Unofficial operations that read an operand.
    pub(super) fn apply_read_unofficial(&mut self, op: Op, v: u8) {
        match op {
            Op::Lax => {
                self.regs.a = v;
                self.regs.x = v;
                self.set_nz(v);
            }
            Op::Anc => {
                self.regs.a &= v;
                self.set_nz(self.regs.a);
                self.set_flag(FLAG_C, self.regs.a & 0x80 != 0);
            }
            Op::Alr => {
                let t = self.regs.a & v;
                self.regs.a = self.lsr(t);
            }
            Op::Arr => {
                let t = self.regs.a & v;
                let r = t >> 1 | self.carry() << 7;
                self.regs.a = r;
                self.set_nz(r);
                self.set_flag(FLAG_C, r & 0x40 != 0);
                self.set_flag(FLAG_V, (r >> 6 ^ r >> 5) & 1 != 0);
            }
            Op::Axs => {
                let t = self.regs.a & self.regs.x;
                self.set_flag(FLAG_C, t >= v);
                self.regs.x = t.wrapping_sub(v);
                self.set_nz(self.regs.x);
            }
            Op::Ane => {
                self.regs.a = (self.regs.a | 0xEE) & self.regs.x & v;
                self.set_nz(self.regs.a);
            }
            Op::Lxa => {
                // Magic constant 0xFF (as blargg's NES tests expect): A = X = imm.
                let r = v;
                self.regs.a = r;
                self.regs.x = r;
                self.set_nz(r);
            }
            Op::Las => {
                let r = v & self.regs.sp;
                self.regs.a = r;
                self.regs.x = r;
                self.regs.sp = r;
                self.set_nz(r);
            }
            _ => {}
        }
    }

    /// Unofficial read-modify-write operations.
    pub(super) fn rmw_unofficial(&mut self, op: Op, v: u8) -> u8 {
        match op {
            Op::Slo => {
                let r = self.asl(v);
                self.regs.a |= r;
                self.set_nz(self.regs.a);
                r
            }
            Op::Rla => {
                let r = self.rol(v);
                self.regs.a &= r;
                self.set_nz(self.regs.a);
                r
            }
            Op::Sre => {
                let r = self.lsr(v);
                self.regs.a ^= r;
                self.set_nz(self.regs.a);
                r
            }
            Op::Rra => {
                let r = self.ror(v);
                self.adc(r);
                r
            }
            Op::Dcp => {
                let r = v.wrapping_sub(1);
                self.compare(self.regs.a, r);
                r
            }
            Op::Isc => {
                let r = v.wrapping_add(1);
                self.adc(!r);
                r
            }
            _ => v,
        }
    }

    /// Store operations (including the unstable SHA/SHX/SHY/TAS).
    pub(super) fn exec_store<B: CpuBus>(
        &mut self,
        bus: &mut B,
        op: Op,
        mode: Mode,
        addr: u16,
        crossed: bool,
    ) {
        let r = self.regs;
        let (value, unstable) = match op {
            Op::Sta => (r.a, false),
            Op::Stx => (r.x, false),
            Op::Sty => (r.y, false),
            Op::Sax => (r.a & r.x, false),
            Op::Shy => (r.y, true),
            Op::Shx => (r.x, true),
            Op::Sha => (r.a & r.x, true),
            _ => {
                self.regs.sp = r.a & r.x;
                (self.regs.sp, true)
            }
        };
        if !unstable {
            self.wr(bus, addr, value);
            return;
        }
        let idx = if mode == Mode::Abx { r.x } else { r.y };
        let base_hi = (addr.wrapping_sub(u16::from(idx)) >> 8) as u8;
        let stored = value & base_hi.wrapping_add(1);
        let target = if crossed {
            u16::from(stored) << 8 | (addr & 0xFF)
        } else {
            addr
        };
        self.wr(bus, target, stored);
    }
}
