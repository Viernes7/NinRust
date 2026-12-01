//! Branches, jumps, calls and returns.

use super::bus::CpuBus;
use super::regs::Cpu;

impl Cpu {
    /// Conditional or unconditional relative branch.
    pub(super) fn branch<B: CpuBus>(&mut self, bus: &mut B, taken: bool) {
        let off = self.fetch(bus) as i8;
        if taken {
            bus.idle();
            let old = self.r.pc;
            self.r.pc = old.wrapping_add(off as u16);
            if self.r.e && (old ^ self.r.pc) & 0xFF00 != 0 {
                bus.idle();
            }
        }
    }

    /// BRL: 16-bit relative branch.
    pub(super) fn brl<B: CpuBus>(&mut self, bus: &mut B) {
        let off = self.fetch16(bus);
        bus.idle();
        self.r.pc = self.r.pc.wrapping_add(off);
    }

    pub(super) fn jmp_abs<B: CpuBus>(&mut self, bus: &mut B) {
        self.r.pc = self.fetch16(bus);
    }

    pub(super) fn jml_long<B: CpuBus>(&mut self, bus: &mut B) {
        let pc = self.fetch16(bus);
        self.r.pb = self.fetch(bus);
        self.r.pc = pc;
    }

    /// JMP (abs): pointer in bank 0.
    pub(super) fn jmp_ind<B: CpuBus>(&mut self, bus: &mut B) {
        let a = self.fetch16(bus);
        let lo = bus.read(u32::from(a));
        let hi = bus.read(u32::from(a.wrapping_add(1)));
        self.r.pc = u16::from_le_bytes([lo, hi]);
    }

    /// JMP (abs,X): pointer in the program bank.
    pub(super) fn jmp_ind_x<B: CpuBus>(&mut self, bus: &mut B) {
        let a = self.fetch16(bus);
        bus.idle();
        self.r.pc = self.read_pb16(bus, a.wrapping_add(self.xi()));
    }

    /// JML [abs]: 24-bit pointer in bank 0.
    pub(super) fn jml_ind<B: CpuBus>(&mut self, bus: &mut B) {
        let a = self.fetch16(bus);
        let lo = bus.read(u32::from(a));
        let hi = bus.read(u32::from(a.wrapping_add(1)));
        let bank = bus.read(u32::from(a.wrapping_add(2)));
        self.r.pc = u16::from_le_bytes([lo, hi]);
        self.r.pb = bank;
    }

    fn read_pb16<B: CpuBus>(&mut self, bus: &mut B, a: u16) -> u16 {
        let base = u32::from(self.r.pb) << 16;
        let lo = bus.read(base | u32::from(a));
        let hi = bus.read(base | u32::from(a.wrapping_add(1)));
        u16::from_le_bytes([lo, hi])
    }

    pub(super) fn jsr_abs<B: CpuBus>(&mut self, bus: &mut B) {
        let target = self.fetch16(bus);
        bus.idle();
        let ret = self.r.pc.wrapping_sub(1);
        self.push16(bus, ret);
        self.r.pc = target;
    }

    pub(super) fn jsl<B: CpuBus>(&mut self, bus: &mut B) {
        let target = self.fetch16(bus);
        let pb = self.r.pb;
        self.push_n(bus, pb);
        bus.idle();
        let bank = self.fetch(bus);
        let ret = self.r.pc.wrapping_sub(1);
        self.push16_n(bus, ret);
        self.r.pb = bank;
        self.r.pc = target;
    }

    /// JSR (abs,X).
    pub(super) fn jsr_ind_x<B: CpuBus>(&mut self, bus: &mut B) {
        let lo = self.fetch(bus);
        let pc = self.r.pc;
        self.push16_n(bus, pc);
        let hi = self.fetch(bus);
        bus.idle();
        let a = u16::from_le_bytes([lo, hi]);
        self.r.pc = self.read_pb16(bus, a.wrapping_add(self.xi()));
    }

    pub(super) fn rts<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        let v = self.pull16(bus);
        bus.idle();
        self.r.pc = v.wrapping_add(1);
    }

    pub(super) fn rtl<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        let v = self.pull16_n(bus);
        self.r.pb = self.pull_n(bus);
        self.r.pc = v.wrapping_add(1);
    }

    pub(super) fn rti<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        let p = self.pull(bus);
        self.set_p(p);
        self.r.pc = self.pull16(bus);
        if !self.r.e {
            self.r.pb = self.pull(bus);
        }
    }
}
