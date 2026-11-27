//! Load, push and pop instructions.

use super::{Cpu, CpuBus};

impl Cpu {
    /// LD (nn),SP: 5 cycles total.
    pub(super) fn ld_nn_sp<B: CpuBus>(&mut self, bus: &mut B) {
        let addr = self.fetch16(bus);
        let sp = self.regs.sp;
        bus.write(addr, sp as u8);
        bus.write(addr.wrapping_add(1), (sp >> 8) as u8);
    }

    /// LD (BC/DE/HL+/HL-),A and LD A,(BC/DE/HL+/HL-); `y` is the opcode field.
    pub(super) fn ld_indirect<B: CpuBus>(&mut self, bus: &mut B, y: u8) {
        let pair = y >> 1;
        let addr = match pair {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            _ => self.regs.hl(),
        };
        if y & 1 == 0 {
            bus.write(addr, self.regs.a);
        } else {
            self.regs.a = bus.read(addr);
        }
        match pair {
            2 => self.regs.set_hl(addr.wrapping_add(1)),
            3 => self.regs.set_hl(addr.wrapping_sub(1)),
            _ => {}
        }
    }

    /// LDH (n),A (y=4) and LDH A,(n) (y=6).
    pub(super) fn ld_io_abs<B: CpuBus>(&mut self, bus: &mut B, y: u8) {
        let addr = 0xFF00 | u16::from(self.fetch8(bus));
        if y == 4 {
            bus.write(addr, self.regs.a);
        } else {
            self.regs.a = bus.read(addr);
        }
    }

    /// 0xE2/0xEA/0xF2/0xFA: LDH (C),A; LD (nn),A; LDH A,(C); LD A,(nn).
    pub(super) fn ld_io_ind<B: CpuBus>(&mut self, bus: &mut B, y: u8) {
        let addr = if y & 1 == 0 {
            0xFF00 | u16::from(self.regs.c)
        } else {
            self.fetch16(bus)
        };
        if y & 2 == 0 {
            bus.write(addr, self.regs.a);
        } else {
            self.regs.a = bus.read(addr);
        }
    }

    /// PUSH rr (BC DE HL AF): 4 cycles.
    pub(super) fn push_rr<B: CpuBus>(&mut self, bus: &mut B, p: u8) {
        let v = if p & 3 == 3 {
            self.regs.af()
        } else {
            self.rr(p)
        };
        self.push16(bus, v);
    }

    /// POP rr (BC DE HL AF): 3 cycles; F low nibble is cleared.
    pub(super) fn pop_rr<B: CpuBus>(&mut self, bus: &mut B, p: u8) {
        let v = self.pop16(bus);
        if p & 3 == 3 {
            self.regs.set_af(v);
        } else {
            self.set_rr(p, v);
        }
    }
}
