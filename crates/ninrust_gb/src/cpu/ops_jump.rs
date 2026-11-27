//! Jumps, calls, returns and restarts.

use super::{Cpu, CpuBus};

impl Cpu {
    /// JR e / JR cc,e: 2 cycles, +1 when taken.
    pub(super) fn jr<B: CpuBus>(&mut self, bus: &mut B, taken: bool) {
        let e = self.fetch8(bus) as i8;
        if taken {
            bus.tick();
            self.regs.pc = self.regs.pc.wrapping_add(e as u16);
        }
    }

    /// JP nn.
    pub(super) fn jp_always<B: CpuBus>(&mut self, bus: &mut B) {
        let addr = self.fetch16(bus);
        bus.tick();
        self.regs.pc = addr;
    }

    /// JP cc,nn: 3 cycles, 4 when taken.
    pub(super) fn jp<B: CpuBus>(&mut self, bus: &mut B, cc: u8) {
        let addr = self.fetch16(bus);
        if self.cond(cc) {
            bus.tick();
            self.regs.pc = addr;
        }
    }

    /// CALL nn: 6 cycles.
    pub(super) fn call_always<B: CpuBus>(&mut self, bus: &mut B) {
        let addr = self.fetch16(bus);
        self.push16(bus, self.regs.pc);
        self.regs.pc = addr;
    }

    /// CALL cc,nn: 3 cycles, 6 when taken.
    pub(super) fn call<B: CpuBus>(&mut self, bus: &mut B, cc: u8) {
        let addr = self.fetch16(bus);
        if self.cond(cc) {
            self.push16(bus, self.regs.pc);
            self.regs.pc = addr;
        }
    }

    /// RET: 4 cycles.
    pub(super) fn ret<B: CpuBus>(&mut self, bus: &mut B) {
        let addr = self.pop16(bus);
        bus.tick();
        self.regs.pc = addr;
    }

    /// RET cc: 2 cycles, 5 when taken.
    pub(super) fn ret_cc<B: CpuBus>(&mut self, bus: &mut B, cc: u8) {
        bus.tick();
        if self.cond(cc) {
            self.ret(bus);
        }
    }

    /// RST: push PC and jump to `y * 8`; 4 cycles.
    pub(super) fn rst<B: CpuBus>(&mut self, bus: &mut B, y: u8) {
        self.push16(bus, self.regs.pc);
        self.regs.pc = u16::from(y) * 8;
    }
}
