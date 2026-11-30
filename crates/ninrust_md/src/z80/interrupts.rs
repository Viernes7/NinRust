//! Interrupt acceptance (INT in IM 0/1/2 and NMI).

use super::{Z80, Z80Bus};

impl Z80 {
    fn leave_halt(&mut self) {
        self.regs.halted = false;
    }

    /// Accepts a maskable interrupt. The data bus is assumed to read `0xFF`
    /// (as on the Mega Drive), so IM 0 behaves as `RST 38h`.
    pub(super) fn accept_int<B: Z80Bus>(&mut self, bus: &mut B) -> u32 {
        self.leave_halt();
        self.regs.iff1 = false;
        self.regs.iff2 = false;
        self.inc_r();
        let pc = self.regs.pc;
        match self.regs.im {
            2 => {
                self.t = 7;
                self.push16(bus, pc);
                let vector = u16::from_be_bytes([self.regs.i, 0xFF]);
                let target = self.rd16(bus, vector);
                self.regs.pc = target;
            }
            _ => {
                self.t = 7;
                self.push16(bus, pc);
                self.regs.pc = 0x0038;
            }
        }
        self.regs.wz = self.regs.pc;
        self.t
    }

    /// Accepts a non-maskable interrupt (jump to 0x0066, 11 T-states).
    pub(super) fn accept_nmi<B: Z80Bus>(&mut self, bus: &mut B) -> u32 {
        self.leave_halt();
        self.regs.iff2 = self.regs.iff1;
        self.regs.iff1 = false;
        self.inc_r();
        let pc = self.regs.pc;
        self.t = 5;
        self.push16(bus, pc);
        self.regs.pc = 0x0066;
        self.regs.wz = 0x0066;
        self.t
    }
}
