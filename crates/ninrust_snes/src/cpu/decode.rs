//! Instruction stepping and opcode decoding.

use super::addressing::Mode;
use super::alu::Rmw;
use super::bus::CpuBus;
use super::interrupts::Hw;
use super::ops::{Rd, St};
use super::ops_misc::Reg;
use super::regs::{Cpu, FLAG_C, FLAG_D, FLAG_I, FLAG_N, FLAG_V, FLAG_Z};

/// Mode of the ALU group (`ORA AND EOR ADC STA LDA CMP SBC`) from the low five opcode bits.
fn alu_mode(op: u8) -> Option<Mode> {
    Some(match op & 0x1F {
        0x01 => Mode::DpIndX,
        0x03 => Mode::Sr,
        0x05 => Mode::Dp,
        0x07 => Mode::DpIndL,
        0x09 => Mode::Imm,
        0x0D => Mode::Abs,
        0x0F => Mode::Long,
        0x11 => Mode::DpIndY,
        0x12 => Mode::DpInd,
        0x13 => Mode::SrIndY,
        0x15 => Mode::DpX,
        0x17 => Mode::DpIndLY,
        0x19 => Mode::AbsY,
        0x1D => Mode::AbsX,
        0x1F => Mode::LongX,
        _ => return None,
    })
}

/// Mode of the shift / inc / dec / TSB / TRB memory forms.
fn rmw_mode(op: u8) -> Mode {
    match op & 0x1F {
        0x04 | 0x06 => Mode::Dp,
        0x0C | 0x0E => Mode::Abs,
        0x14 | 0x16 => Mode::DpX,
        _ => Mode::AbsX,
    }
}

const ALU_READ: [Rd; 8] = [
    Rd::Ora,
    Rd::And,
    Rd::Eor,
    Rd::Adc,
    Rd::Ora,
    Rd::Lda,
    Rd::Cmp,
    Rd::Sbc,
];

impl Cpu {
    /// Executes one instruction or interrupt entry (or one idle cycle while WAI/STP).
    pub fn step<B: CpuBus>(&mut self, bus: &mut B) {
        if self.stopped {
            bus.idle();
            return;
        }
        if bus.nmi_pending() {
            self.waiting = false;
            self.hw_interrupt(bus, Hw::Nmi);
            return;
        }
        let irq = bus.irq_line();
        if self.waiting {
            if !irq {
                bus.idle();
                return;
            }
            self.waiting = false;
        }
        if irq && !self.flag(FLAG_I) {
            self.hw_interrupt(bus, Hw::Irq);
            return;
        }
        if self.r.e {
            self.r.s = 0x0100 | (self.r.s & 0xFF);
        }
        let op = self.fetch(bus);
        self.execute(bus, op);
        if self.r.e {
            self.r.s = 0x0100 | (self.r.s & 0xFF);
        }
    }

    fn execute<B: CpuBus>(&mut self, bus: &mut B, op: u8) {
        let alu = if op == 0x89 { None } else { alu_mode(op) };
        if let Some(mode) = alu {
            match op >> 5 {
                4 => self.exec_store(bus, mode, St::A),
                k => self.exec_read(bus, mode, ALU_READ[usize::from(k)]),
            }
            return;
        }
        match op {
            0x00 => self.soft_interrupt(bus, false),
            0x02 => self.soft_interrupt(bus, true),
            0x10 => self.branch(bus, !self.flag(FLAG_N)),
            0x30 => self.branch(bus, self.flag(FLAG_N)),
            0x50 => self.branch(bus, !self.flag(FLAG_V)),
            0x70 => self.branch(bus, self.flag(FLAG_V)),
            0x80 => self.branch(bus, true),
            0x90 => self.branch(bus, !self.flag(FLAG_C)),
            0xB0 => self.branch(bus, self.flag(FLAG_C)),
            0xD0 => self.branch(bus, !self.flag(FLAG_Z)),
            0xF0 => self.branch(bus, self.flag(FLAG_Z)),
            0x82 => self.brl(bus),
            0x4C => self.jmp_abs(bus),
            0x5C => self.jml_long(bus),
            0x6C => self.jmp_ind(bus),
            0x7C => self.jmp_ind_x(bus),
            0xDC => self.jml_ind(bus),
            0x20 => self.jsr_abs(bus),
            0x22 => self.jsl(bus),
            0xFC => self.jsr_ind_x(bus),
            0x60 => self.rts(bus),
            0x6B => self.rtl(bus),
            0x40 => self.rti(bus),
            // Memory reads outside the ALU group.
            0x24 => self.exec_read(bus, Mode::Dp, Rd::Bit),
            0x2C => self.exec_read(bus, Mode::Abs, Rd::Bit),
            0x34 => self.exec_read(bus, Mode::DpX, Rd::Bit),
            0x3C => self.exec_read(bus, Mode::AbsX, Rd::Bit),
            0x89 => self.exec_read(bus, Mode::Imm, Rd::Bit),
            0xA0 => self.exec_read(bus, Mode::Imm, Rd::Ldy),
            0xA4 => self.exec_read(bus, Mode::Dp, Rd::Ldy),
            0xAC => self.exec_read(bus, Mode::Abs, Rd::Ldy),
            0xB4 => self.exec_read(bus, Mode::DpX, Rd::Ldy),
            0xBC => self.exec_read(bus, Mode::AbsX, Rd::Ldy),
            0xA2 => self.exec_read(bus, Mode::Imm, Rd::Ldx),
            0xA6 => self.exec_read(bus, Mode::Dp, Rd::Ldx),
            0xAE => self.exec_read(bus, Mode::Abs, Rd::Ldx),
            0xB6 => self.exec_read(bus, Mode::DpY, Rd::Ldx),
            0xBE => self.exec_read(bus, Mode::AbsY, Rd::Ldx),
            0xC0 => self.exec_read(bus, Mode::Imm, Rd::Cpy),
            0xC4 => self.exec_read(bus, Mode::Dp, Rd::Cpy),
            0xCC => self.exec_read(bus, Mode::Abs, Rd::Cpy),
            0xE0 => self.exec_read(bus, Mode::Imm, Rd::Cpx),
            0xE4 => self.exec_read(bus, Mode::Dp, Rd::Cpx),
            0xEC => self.exec_read(bus, Mode::Abs, Rd::Cpx),
            // Stores.
            0x84 => self.exec_store(bus, Mode::Dp, St::Y),
            0x8C => self.exec_store(bus, Mode::Abs, St::Y),
            0x94 => self.exec_store(bus, Mode::DpX, St::Y),
            0x86 => self.exec_store(bus, Mode::Dp, St::X),
            0x8E => self.exec_store(bus, Mode::Abs, St::X),
            0x96 => self.exec_store(bus, Mode::DpY, St::X),
            0x64 => self.exec_store(bus, Mode::Dp, St::Z),
            0x74 => self.exec_store(bus, Mode::DpX, St::Z),
            0x9C => self.exec_store(bus, Mode::Abs, St::Z),
            0x9E => self.exec_store(bus, Mode::AbsX, St::Z),
            // Read-modify-write.
            0x04 | 0x0C => self.exec_rmw(bus, rmw_mode(op), Rmw::Tsb),
            0x14 => self.exec_rmw(bus, Mode::Dp, Rmw::Trb),
            0x1C => self.exec_rmw(bus, Mode::Abs, Rmw::Trb),
            0x06 | 0x0E | 0x16 | 0x1E => self.exec_rmw(bus, rmw_mode(op), Rmw::Asl),
            0x26 | 0x2E | 0x36 | 0x3E => self.exec_rmw(bus, rmw_mode(op), Rmw::Rol),
            0x46 | 0x4E | 0x56 | 0x5E => self.exec_rmw(bus, rmw_mode(op), Rmw::Lsr),
            0x66 | 0x6E | 0x76 | 0x7E => self.exec_rmw(bus, rmw_mode(op), Rmw::Ror),
            0xC6 | 0xCE | 0xD6 | 0xDE => self.exec_rmw(bus, rmw_mode(op), Rmw::Dec),
            0xE6 | 0xEE | 0xF6 | 0xFE => self.exec_rmw(bus, rmw_mode(op), Rmw::Inc),
            0x0A => self.exec_acc(bus, Rmw::Asl),
            0x2A => self.exec_acc(bus, Rmw::Rol),
            0x4A => self.exec_acc(bus, Rmw::Lsr),
            0x6A => self.exec_acc(bus, Rmw::Ror),
            0x1A => self.exec_acc(bus, Rmw::Inc),
            0x3A => self.exec_acc(bus, Rmw::Dec),
            // Stack.
            0x48 => self.push_reg(bus, Reg::A),
            0xDA => self.push_reg(bus, Reg::X),
            0x5A => self.push_reg(bus, Reg::Y),
            0x68 => self.pull_reg(bus, Reg::A),
            0xFA => self.pull_reg(bus, Reg::X),
            0x7A => self.pull_reg(bus, Reg::Y),
            0x08 => self.php(bus),
            0x28 => self.plp(bus),
            0x0B => self.phd(bus),
            0x2B => self.pld(bus),
            0x4B => self.phb(bus, self.r.pb),
            0x8B => self.phb(bus, self.r.db),
            0xAB => self.plb(bus),
            0xF4 => self.pea(bus),
            0xD4 => self.pei(bus),
            0x62 => self.per(bus),
            // Misc.
            0xC2 => self.rep_sep(bus, false),
            0xE2 => self.rep_sep(bus, true),
            0xFB => self.xce(bus),
            0xEB => self.xba(bus),
            0x54 => self.block_move(bus, true),
            0x44 => self.block_move(bus, false),
            0xCB => self.wai(bus),
            0xDB => self.stp(bus),
            0x42 => {
                self.r.pc = self.r.pc.wrapping_add(1);
                bus.idle();
            }
            _ => self.implied(bus, op),
        }
    }

    /// Two-cycle implied instructions (flags, transfers, increments, NOP).
    fn implied<B: CpuBus>(&mut self, bus: &mut B, op: u8) {
        bus.idle();
        let r = self.r;
        match op {
            0x18 => self.set_flag(FLAG_C, false),
            0x38 => self.set_flag(FLAG_C, true),
            0x58 => self.set_flag(FLAG_I, false),
            0x78 => self.set_flag(FLAG_I, true),
            0xB8 => self.set_flag(FLAG_V, false),
            0xD8 => self.set_flag(FLAG_D, false),
            0xF8 => self.set_flag(FLAG_D, true),
            0xAA => self.set_x(r.a),
            0xA8 => self.set_y(r.a),
            0x8A => self.set_a_nz(r.x),
            0x98 => self.set_a_nz(r.y),
            0xBA => self.set_x(r.s),
            0x9A => self.txs(),
            0x9B => self.set_y(r.x),
            0xBB => self.set_x(r.y),
            0xE8 => self.set_x(r.x.wrapping_add(1)),
            0xCA => self.set_x(r.x.wrapping_sub(1)),
            0xC8 => self.set_y(r.y.wrapping_add(1)),
            0x88 => self.set_y(r.y.wrapping_sub(1)),
            0x1B => self.tcs(),
            0x3B => {
                self.r.a = r.s;
                self.set_nz(r.s, true);
            }
            0x5B => {
                self.r.d = r.a;
                self.set_nz(r.a, true);
            }
            0x7B => {
                self.r.a = r.d;
                self.set_nz(r.d, true);
            }
            _ => {}
        }
    }
}
