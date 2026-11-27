//! Sharp SM83 CPU (Game Boy). Time advances only through [`CpuBus`] calls, so
//! each instruction issues exactly one bus access or tick per M-cycle,
//! including the opcode fetch.
//!
//! Documented simplifications:
//! - STOP reads its operand byte and then calls `bus.speed_switch()`. The
//!   switch takes effect immediately (the ~2050 M-cycle pause of real hardware
//!   is not modelled); without an armed switch STOP is a 2 M-cycle NOP.
//! - Interrupt dispatch re-checks pending interrupts after the high PC byte
//!   push ("ie_push" quirk): if none is pending any more, PC becomes 0x0000.
//! - The 5th dispatch cycle (PC load) is a trailing `tick`.

pub mod bus;
mod decode;
mod ops_alu;
mod ops_bit;
mod ops_jump;
mod ops_load;
mod ops_misc;
pub mod registers;
#[cfg(test)]
mod test_bus;
#[cfg(test)]
mod tests_alu;
#[cfg(test)]
mod tests_cgb;
#[cfg(test)]
mod tests_cycles;
#[cfg(test)]
mod tests_flow;

pub use bus::CpuBus;
pub use registers::Registers;

use crate::interrupts;
use ninrust_core::{CoreResult, StateReader, StateWriter};

/// The SM83 CPU core.
#[derive(Clone, Debug)]
pub struct Cpu {
    /// Register file.
    pub regs: Registers,
    ime: bool,
    /// Set by EI; IME turns on after the following instruction.
    ime_pending: bool,
    halted: bool,
    /// HALT executed with IME=0 and an interrupt pending: next opcode fetch does not advance PC.
    halt_bug: bool,
    locked: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    /// Creates a CPU in the post-boot DMG state.
    pub fn new() -> Self {
        Self {
            regs: Registers::post_boot_dmg(),
            ime: false,
            ime_pending: false,
            halted: false,
            halt_bug: false,
            locked: false,
        }
    }

    /// Creates a CPU in the post-boot state of `model` (CGB: A = 0x11).
    pub fn for_model(model: crate::model::Model) -> Self {
        let mut cpu = Self::new();
        if model.is_cgb() {
            cpu.regs = Registers::post_boot_cgb();
        }
        cpu
    }

    /// Returns the interrupt master enable flag.
    pub fn ime(&self) -> bool {
        self.ime
    }
    /// Returns whether the CPU is in HALT.
    pub fn is_halted(&self) -> bool {
        self.halted
    }
    /// Returns whether the CPU hit an illegal opcode and is locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Executes one unit of work: interrupt dispatch, an idle halted/locked
    /// cycle, or one instruction.
    pub fn step<B: CpuBus>(&mut self, bus: &mut B) {
        if self.locked {
            bus.tick();
            return;
        }
        let pending = bus.pending_interrupts();
        if self.halted {
            if pending == 0 {
                bus.tick();
                return;
            }
            self.halted = false;
        }
        if self.ime && pending != 0 {
            self.dispatch(bus);
            return;
        }
        let enable_ime = self.ime_pending;
        let op = self.fetch_opcode(bus);
        self.execute(bus, op);
        if enable_ime && self.ime_pending {
            self.ime = true;
            self.ime_pending = false;
        }
    }

    /// Interrupt dispatch: 5 M-cycles.
    fn dispatch<B: CpuBus>(&mut self, bus: &mut B) {
        self.ime = false;
        self.ime_pending = false;
        bus.tick();
        bus.tick();
        let pc = self.regs.pc;
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, (pc >> 8) as u8);
        let pending = bus.pending_interrupts();
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, pc as u8);
        bus.tick();
        match interrupts::highest_priority(pending) {
            Some(bit) => {
                bus.acknowledge_interrupt(bit);
                self.regs.pc = interrupts::vector(bit).unwrap_or(0);
            }
            None => self.regs.pc = 0,
        }
    }

    /// Fetches an opcode byte, honouring the HALT bug (PC not advanced once).
    fn fetch_opcode<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.regs.pc);
        if self.halt_bug {
            self.halt_bug = false;
        } else {
            self.regs.pc = self.regs.pc.wrapping_add(1);
        }
        v
    }

    fn fetch8<B: CpuBus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        v
    }

    fn fetch16<B: CpuBus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.fetch8(bus);
        let hi = self.fetch8(bus);
        u16::from_le_bytes([lo, hi])
    }

    /// Internal tick, then high byte, then low byte.
    fn push16<B: CpuBus>(&mut self, bus: &mut B, v: u16) {
        bus.tick();
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, (v >> 8) as u8);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, v as u8);
    }

    fn pop16<B: CpuBus>(&mut self, bus: &mut B) -> u16 {
        let lo = bus.read(self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(1);
        let hi = bus.read(self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(1);
        u16::from_le_bytes([lo, hi])
    }

    /// Reads 8-bit operand `idx` (B C D E H L (HL) A); (HL) costs a cycle.
    fn read_r8<B: CpuBus>(&mut self, bus: &mut B, idx: u8) -> u8 {
        match idx & 7 {
            0 => self.regs.b,
            1 => self.regs.c,
            2 => self.regs.d,
            3 => self.regs.e,
            4 => self.regs.h,
            5 => self.regs.l,
            6 => bus.read(self.regs.hl()),
            _ => self.regs.a,
        }
    }

    /// Writes 8-bit operand `idx`; (HL) costs a cycle.
    fn write_r8<B: CpuBus>(&mut self, bus: &mut B, idx: u8, v: u8) {
        match idx & 7 {
            0 => self.regs.b = v,
            1 => self.regs.c = v,
            2 => self.regs.d = v,
            3 => self.regs.e = v,
            4 => self.regs.h = v,
            5 => self.regs.l = v,
            6 => bus.write(self.regs.hl(), v),
            _ => self.regs.a = v,
        }
    }

    /// Reads 16-bit register `idx` (BC DE HL SP).
    fn rr(&self, idx: u8) -> u16 {
        match idx & 3 {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => self.regs.hl(),
            _ => self.regs.sp,
        }
    }

    fn set_rr(&mut self, idx: u8, v: u16) {
        match idx & 3 {
            0 => self.regs.set_bc(v),
            1 => self.regs.set_de(v),
            2 => self.regs.set_hl(v),
            _ => self.regs.sp = v,
        }
    }

    /// Evaluates condition `cc` (NZ Z NC C).
    fn cond(&self, cc: u8) -> bool {
        match cc & 3 {
            0 => !self.regs.flag(registers::FLAG_Z),
            1 => self.regs.flag(registers::FLAG_Z),
            2 => !self.regs.flag(registers::FLAG_C),
            _ => self.regs.flag(registers::FLAG_C),
        }
    }

    /// Writes all CPU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        let r = &self.regs;
        for v in [r.a, r.f, r.b, r.c, r.d, r.e, r.h, r.l] {
            w.write_u8(v);
        }
        w.write_u16(r.sp);
        w.write_u16(r.pc);
        for v in [
            self.ime,
            self.ime_pending,
            self.halted,
            self.halt_bug,
            self.locked,
        ] {
            w.write_bool(v);
        }
    }

    /// Restores CPU state written by [`Cpu::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let a = r.read_u8()?;
        let f = r.read_u8()? & 0xF0;
        let b = r.read_u8()?;
        let c = r.read_u8()?;
        let d = r.read_u8()?;
        let e = r.read_u8()?;
        let h = r.read_u8()?;
        let l = r.read_u8()?;
        let sp = r.read_u16()?;
        let pc = r.read_u16()?;
        self.regs = Registers {
            a,
            f,
            b,
            c,
            d,
            e,
            h,
            l,
            sp,
            pc,
        };
        self.ime = r.read_bool()?;
        self.ime_pending = r.read_bool()?;
        self.halted = r.read_bool()?;
        self.halt_bug = r.read_bool()?;
        self.locked = r.read_bool()?;
        Ok(())
    }
}
