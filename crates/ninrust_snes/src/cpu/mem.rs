//! Instruction fetch, stack and effective-address memory access.

use super::addressing::Ea;
use super::bus::CpuBus;
use super::regs::Cpu;

impl Cpu {
    /// Reads the next program byte and advances PC (wraps inside the bank).
    pub(super) fn fetch<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        let addr = (u32::from(self.r.pb) << 16) | u32::from(self.r.pc);
        self.r.pc = self.r.pc.wrapping_add(1);
        bus.read(addr)
    }

    pub(super) fn fetch16<B: CpuBus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch(bus);
        let hi = self.fetch(bus);
        u16::from_le_bytes([lo, hi])
    }

    /// Push that wraps inside page 1 in emulation mode.
    pub(super) fn push<B: CpuBus>(&mut self, bus: &mut B, v: u8) {
        bus.write(u32::from(self.r.s), v);
        self.r.s = if self.r.e {
            (self.r.s & 0xFF00) | (self.r.s.wrapping_sub(1) & 0xFF)
        } else {
            self.r.s.wrapping_sub(1)
        };
    }

    /// Pull that wraps inside page 1 in emulation mode.
    pub(super) fn pull<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        self.r.s = if self.r.e {
            (self.r.s & 0xFF00) | (self.r.s.wrapping_add(1) & 0xFF)
        } else {
            self.r.s.wrapping_add(1)
        };
        bus.read(u32::from(self.r.s))
    }

    /// Push used by the "new" 65C816 instructions (no page-1 wrap).
    pub(super) fn push_n<B: CpuBus>(&mut self, bus: &mut B, v: u8) {
        bus.write(u32::from(self.r.s), v);
        self.r.s = self.r.s.wrapping_sub(1);
    }

    /// Pull used by the "new" 65C816 instructions (no page-1 wrap).
    pub(super) fn pull_n<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        self.r.s = self.r.s.wrapping_add(1);
        bus.read(u32::from(self.r.s))
    }

    /// Pushes a 16-bit value, high byte first.
    pub(super) fn push16<B: CpuBus>(&mut self, bus: &mut B, v: u16) {
        self.push(bus, (v >> 8) as u8);
        self.push(bus, v as u8);
    }

    pub(super) fn push16_n<B: CpuBus>(&mut self, bus: &mut B, v: u16) {
        self.push_n(bus, (v >> 8) as u8);
        self.push_n(bus, v as u8);
    }

    pub(super) fn pull16<B: CpuBus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.pull(bus);
        let hi = self.pull(bus);
        u16::from_le_bytes([lo, hi])
    }

    pub(super) fn pull16_n<B: CpuBus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.pull_n(bus);
        let hi = self.pull_n(bus);
        u16::from_le_bytes([lo, hi])
    }

    /// Reads 8 or 16 bits (low byte first) at an effective address.
    pub(super) fn read_ea<B: CpuBus>(&mut self, bus: &mut B, ea: Ea, wide: bool) -> u16 {
        let lo = u16::from(bus.read(ea.lo));
        if wide {
            lo | (u16::from(bus.read(ea.hi)) << 8)
        } else {
            lo
        }
    }

    /// Writes 8 or 16 bits (low byte first) at an effective address.
    pub(super) fn write_ea<B: CpuBus>(&mut self, bus: &mut B, ea: Ea, v: u16, wide: bool) {
        bus.write(ea.lo, v as u8);
        if wide {
            bus.write(ea.hi, (v >> 8) as u8);
        }
    }
}
