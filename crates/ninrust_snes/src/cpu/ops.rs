//! Data instructions that use the shared addressing modes.

use super::addressing::Mode;
use super::alu::Rmw;
use super::bus::CpuBus;
use super::regs::Cpu;

/// Instructions that read an operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Rd {
    Ora,
    And,
    Eor,
    Adc,
    Sbc,
    Cmp,
    Lda,
    Bit,
    Ldx,
    Ldy,
    Cpx,
    Cpy,
}

/// Source register of a store.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum St {
    A,
    X,
    Y,
    Z,
}

impl Cpu {
    /// Executes a read-type instruction in the given mode.
    pub(super) fn exec_read<B: CpuBus>(&mut self, bus: &mut B, mode: Mode, op: Rd) {
        let wide = match op {
            Rd::Ldx | Rd::Ldy | Rd::Cpx | Rd::Cpy => !self.x8(),
            _ => !self.m8(),
        };
        let v = if mode == Mode::Imm {
            let lo = u16::from(self.fetch(bus));
            if wide {
                lo | (u16::from(self.fetch(bus)) << 8)
            } else {
                lo
            }
        } else {
            let ea = self.ea(bus, mode, false);
            self.read_ea(bus, ea, wide)
        };
        let a = self.r.a;
        match op {
            Rd::Ora => self.set_a_nz(a | v),
            Rd::And => self.set_a_nz(a & v),
            Rd::Eor => self.set_a_nz(a ^ v),
            Rd::Lda => self.set_a_nz(v),
            Rd::Adc => self.do_adc(v, wide),
            Rd::Sbc => self.do_sbc(v, wide),
            Rd::Cmp => self.do_cmp(a, v, wide),
            Rd::Bit => self.do_bit(v, wide, mode == Mode::Imm),
            Rd::Ldx => self.set_x(v),
            Rd::Ldy => self.set_y(v),
            Rd::Cpx => self.do_cmp(self.r.x, v, wide),
            Rd::Cpy => self.do_cmp(self.r.y, v, wide),
        }
    }

    /// Executes a store in the given mode.
    pub(super) fn exec_store<B: CpuBus>(&mut self, bus: &mut B, mode: Mode, src: St) {
        let (v, wide) = match src {
            St::A => (self.r.a, !self.m8()),
            St::X => (self.r.x, !self.x8()),
            St::Y => (self.r.y, !self.x8()),
            St::Z => (0, !self.m8()),
        };
        let ea = self.ea(bus, mode, true);
        self.write_ea(bus, ea, v, wide);
    }

    /// Read-modify-write on memory (the 16-bit write goes high byte first).
    pub(super) fn exec_rmw<B: CpuBus>(&mut self, bus: &mut B, mode: Mode, op: Rmw) {
        let wide = !self.m8();
        let ea = self.ea(bus, mode, true);
        let v = self.read_ea(bus, ea, wide);
        bus.idle();
        let r = self.rmw_value(op, v, wide);
        if wide {
            bus.write(ea.hi, (r >> 8) as u8);
        }
        bus.write(ea.lo, r as u8);
    }

    /// Accumulator forms (ASL A, INC A, ...).
    pub(super) fn exec_acc<B: CpuBus>(&mut self, bus: &mut B, op: Rmw) {
        bus.idle();
        let wide = !self.m8();
        let r = self.rmw_value(op, self.r.a, wide);
        self.set_a(r, wide);
    }
}
