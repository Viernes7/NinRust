//! Sony SPC700 sound CPU and the project's own IPL boot program (F9.2).
//!
//! Every SMP cycle is exactly one call on the [`SmpBus`] (`read`, `write` or `idle`), in the
//! same order and number as the hardware, so `step` returns the real cycle count.

mod alu;
pub mod bus;
mod exec;
mod exec_ctl;
mod exec_misc;
pub mod ipl;
#[cfg(test)]
mod tests_ipl;
#[cfg(test)]
mod tests_smp;

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

pub use bus::SmpBus;

/// PSW flag masks (bit 7 to bit 0: N V P B H I Z C).
pub mod flags {
    /// Negative.
    pub const N: u8 = 0x80;
    /// Overflow.
    pub const V: u8 = 0x40;
    /// Direct page select (0 = `$00xx`, 1 = `$01xx`).
    pub const P: u8 = 0x20;
    /// Break.
    pub const B: u8 = 0x10;
    /// Half carry.
    pub const H: u8 = 0x08;
    /// Interrupt enable (no effect on this chip).
    pub const I: u8 = 0x04;
    /// Zero.
    pub const Z: u8 = 0x02;
    /// Carry.
    pub const C: u8 = 0x01;
}

/// SPC700 register file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Regs {
    /// Accumulator.
    pub a: u8,
    /// Index X.
    pub x: u8,
    /// Index Y.
    pub y: u8,
    /// Stack pointer (stack lives in page `$01`).
    pub sp: u8,
    /// Program counter.
    pub pc: u16,
    /// Processor status word.
    pub psw: u8,
}

/// The SPC700 core.
#[derive(Debug, Clone, Default)]
pub struct Smp {
    regs: Regs,
    halted: bool,
    cycles: u32,
}

impl Smp {
    /// Creates a core in its power-on state (call [`Smp::reset`] before running).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets registers and loads PC from the reset vector at `$FFFE`.
    pub fn reset<B: SmpBus>(&mut self, bus: &mut B) {
        let lo = bus.read(0xFFFE) as u16;
        let hi = bus.read(0xFFFF) as u16;
        self.regs = Regs {
            sp: 0xEF,
            psw: flags::Z,
            pc: lo | (hi << 8),
            ..Regs::default()
        };
        self.halted = false;
        self.cycles = 0;
    }

    /// Registers (read only).
    pub fn regs(&self) -> &Regs {
        &self.regs
    }

    /// Replaces the registers (tests).
    pub fn set_regs(&mut self, regs: Regs) {
        self.regs = regs;
    }

    /// True after `SLEEP` or `STOP`.
    pub fn halted(&self) -> bool {
        self.halted
    }

    /// Executes one instruction and returns the cycles it took.
    pub fn step<B: SmpBus>(&mut self, bus: &mut B) -> u32 {
        self.cycles = 0;
        if self.halted {
            self.idl(bus);
            return self.cycles;
        }
        let op = self.fetch(bus);
        self.execute(bus, op);
        self.cycles
    }

    /// Serialises the CPU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        let r = &self.regs;
        for v in [r.a, r.x, r.y, r.sp, r.psw] {
            w.write_u8(v);
        }
        w.write_u16(r.pc);
        w.write_bool(self.halted);
    }

    /// Restores the CPU state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.regs.a = r.read_u8()?;
        self.regs.x = r.read_u8()?;
        self.regs.y = r.read_u8()?;
        self.regs.sp = r.read_u8()?;
        self.regs.psw = r.read_u8()?;
        self.regs.pc = r.read_u16()?;
        self.halted = r.read_bool()?;
        Ok(())
    }

    pub(crate) fn rd<B: SmpBus>(&mut self, bus: &mut B, addr: u16) -> u8 {
        self.cycles += 1;
        bus.read(addr)
    }

    pub(crate) fn wr<B: SmpBus>(&mut self, bus: &mut B, addr: u16, v: u8) {
        self.cycles += 1;
        bus.write(addr, v);
    }

    pub(crate) fn idl<B: SmpBus>(&mut self, bus: &mut B) {
        self.cycles += 1;
        bus.idle();
    }

    fn fetch<B: SmpBus>(&mut self, bus: &mut B) -> u8 {
        let v = self.rd(bus, self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        v
    }

    fn fetch_dp<B: SmpBus>(&mut self, bus: &mut B) -> u16 {
        let d = self.fetch(bus);
        self.dp(d)
    }

    fn fetch16<B: SmpBus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch(bus) as u16;
        lo | ((self.fetch(bus) as u16) << 8)
    }

    /// Direct page address for offset `off` (honours the P flag).
    fn dp(&self, off: u8) -> u16 {
        let page = if self.flag(flags::P) { 0x100 } else { 0 };
        page | off as u16
    }

    fn push<B: SmpBus>(&mut self, bus: &mut B, v: u8) {
        let a = 0x100 | self.regs.sp as u16;
        self.wr(bus, a, v);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
    }

    fn pop<B: SmpBus>(&mut self, bus: &mut B) -> u8 {
        self.regs.sp = self.regs.sp.wrapping_add(1);
        let a = 0x100 | self.regs.sp as u16;
        self.rd(bus, a)
    }
}
