//! Zilog Z80 CPU core, executed instruction by instruction.
//!
//! Every access adds its real T-states to an internal counter, so
//! [`Z80::step`] returns exact instruction timings. Undocumented flags (X/Y),
//! MEMPTR/WZ, IXH/IXL, SLL and DDCB register copies are implemented.

mod alu;
mod bus;
mod flags;
mod interrupts;
mod ops_block;
mod ops_cb;
mod ops_ed;
mod ops_index;
mod ops_main;
mod registers;
mod state;

#[cfg(test)]
mod test_bus;
#[cfg(test)]
mod tests_int;
#[cfg(test)]
mod tests_ops;

pub use bus::Z80Bus;
pub use registers::Z80Regs;

/// Z80 CPU.
#[derive(Debug, Clone)]
pub struct Z80 {
    regs: Z80Regs,
    /// T-states accumulated by the instruction in flight.
    t: u32,
    /// Active index prefix: 0, 0xDD (IX) or 0xFD (IY).
    pfx: u8,
    /// Flags written by the current instruction (0 when F was untouched).
    q: u8,
    /// `q` of the previous instruction (used by SCF/CCF).
    prev_q: u8,
    nmi_pending: bool,
}

impl Default for Z80 {
    fn default() -> Self {
        Self::new()
    }
}

impl Z80 {
    /// Creates a CPU in its power-on state.
    pub fn new() -> Self {
        Self {
            regs: Z80Regs::default(),
            t: 0,
            pfx: 0,
            q: 0,
            prev_q: 0,
            nmi_pending: false,
        }
    }

    /// Resets the CPU (PC = 0, interrupts disabled, IM 0).
    pub fn reset(&mut self) {
        let r = &mut self.regs;
        r.pc = 0;
        r.i = 0;
        r.r = 0;
        r.iff1 = false;
        r.iff2 = false;
        r.im = 0;
        r.halted = false;
        r.ei_delay = false;
        r.a = 0xFF;
        r.f = 0xFF;
        r.sp = 0xFFFF;
        self.q = 0;
        self.prev_q = 0;
        self.nmi_pending = false;
    }

    /// Program counter.
    pub fn pc(&self) -> u16 {
        self.regs.pc
    }

    /// Register file.
    pub fn regs(&self) -> &Z80Regs {
        &self.regs
    }

    /// Mutable register file.
    pub fn regs_mut(&mut self) -> &mut Z80Regs {
        &mut self.regs
    }

    /// True while the CPU is stopped by `HALT`.
    pub fn is_halted(&self) -> bool {
        self.regs.halted
    }

    /// Requests a non-maskable interrupt (edge triggered).
    pub fn trigger_nmi(&mut self) {
        self.nmi_pending = true;
    }

    /// Executes one instruction (or accepts one interrupt) and returns the
    /// T-states consumed.
    pub fn step<B: Z80Bus>(&mut self, bus: &mut B) -> u32 {
        self.t = 0;
        self.prev_q = self.q;
        self.q = 0;
        self.pfx = 0;
        let delay = std::mem::take(&mut self.regs.ei_delay);
        if self.nmi_pending {
            self.nmi_pending = false;
            return self.accept_nmi(bus);
        }
        if !delay && self.regs.iff1 && bus.int_line() {
            return self.accept_int(bus);
        }
        if self.regs.halted {
            self.inc_r();
            return 4;
        }
        let mut op = self.fetch_op(bus);
        while op == 0xDD || op == 0xFD {
            self.pfx = op;
            op = self.fetch_op(bus);
        }
        if op == 0xED {
            self.pfx = 0;
            self.exec_ed(bus);
        } else {
            self.exec_main(bus, op);
        }
        self.t
    }

    fn inc_r(&mut self) {
        let r = &mut self.regs.r;
        *r = (*r & 0x80) | (r.wrapping_add(1) & 0x7F);
    }

    /// Opcode fetch (M1): 4 T-states and one refresh increment.
    fn fetch_op<B: Z80Bus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        self.inc_r();
        self.t += 4;
        v
    }

    fn fetch8<B: Z80Bus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        self.t += 3;
        v
    }

    fn fetch16<B: Z80Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch8(bus);
        let hi = self.fetch8(bus);
        u16::from_le_bytes([lo, hi])
    }

    fn rd8<B: Z80Bus>(&mut self, bus: &mut B, addr: u16) -> u8 {
        self.t += 3;
        bus.read(addr)
    }

    fn wr8<B: Z80Bus>(&mut self, bus: &mut B, addr: u16, v: u8) {
        self.t += 3;
        bus.write(addr, v);
    }

    fn rd16<B: Z80Bus>(&mut self, bus: &mut B, addr: u16) -> u16 {
        let lo = self.rd8(bus, addr);
        let hi = self.rd8(bus, addr.wrapping_add(1));
        u16::from_le_bytes([lo, hi])
    }

    fn wr16<B: Z80Bus>(&mut self, bus: &mut B, addr: u16, v: u16) {
        let [lo, hi] = v.to_le_bytes();
        self.wr8(bus, addr, lo);
        self.wr8(bus, addr.wrapping_add(1), hi);
    }

    fn push16<B: Z80Bus>(&mut self, bus: &mut B, v: u16) {
        let [lo, hi] = v.to_le_bytes();
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        self.wr8(bus, self.regs.sp, hi);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        self.wr8(bus, self.regs.sp, lo);
    }

    fn pop16<B: Z80Bus>(&mut self, bus: &mut B) -> u16 {
        let v = self.rd16(bus, self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(2);
        v
    }

    /// Writes F and records it as the flags of this instruction.
    fn set_f(&mut self, f: u8) {
        self.regs.f = f;
        self.q = f;
    }
}
