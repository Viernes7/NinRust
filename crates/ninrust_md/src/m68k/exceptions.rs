//! Exception and interrupt processing.

use super::sr::{S_BIT, T_BIT};
use super::{Bus, M68k};

impl M68k {
    /// Reads the long vector for exception `vec`.
    fn read_vector(&mut self, b: Bus, vec: u32) -> u32 {
        let addr = vec * 4;
        let hi = u32::from(self.rd16(b, addr));
        (hi << 16) | u32::from(self.rd16(b, addr + 2))
    }

    /// Enters supervisor mode with trace off, returning the old SR.
    fn enter_supervisor(&mut self) -> u16 {
        let old = self.sr;
        self.sr = (self.sr | S_BIT) & !T_BIT;
        old
    }

    /// Standard three-word exception: pushes `pc` and SR, then jumps through the vector.
    pub(crate) fn take_exception(&mut self, b: Bus, vec: u32, pc: u32, idle: u32) {
        let old = self.enter_supervisor();
        self.fault = None;
        self.push32(b, pc);
        self.push16(b, old);
        self.pc = self.read_vector(b, vec);
        self.cyc += idle;
        if self.fault.take().is_some() {
            self.halted = true;
        }
    }

    /// Autovectored interrupt entry (44 cycles).
    pub(crate) fn interrupt(&mut self, b: Bus, level: u8) {
        let old = self.enter_supervisor();
        self.sr = (self.sr & !0x0700) | (u16::from(level & 7) << 8);
        let pc = self.pc;
        self.push32(b, pc);
        self.push16(b, old);
        self.pc = self.read_vector(b, 24 + u32::from(level & 7));
        self.cyc += 24;
        if self.fault.take().is_some() {
            self.halted = true;
        }
    }

    /// Address error: 14-byte group 0 frame (vector 3).
    pub(crate) fn address_error(&mut self, b: Bus) {
        let Some(f) = self.fault.take() else { return };
        let was_super = self.sr & S_BIT != 0;
        let old = self.enter_supervisor();
        let fc: u16 = match (f.program, was_super) {
            (true, true) => 6,
            (true, false) => 2,
            (false, true) => 5,
            (false, false) => 1,
        };
        let status =
            (self.ir & 0xFFE0) | (u16::from(f.read) << 4) | (u16::from(f.program) << 3) | fc;
        let pc = f.pc;
        self.push32(b, pc);
        self.push16(b, old);
        self.push16(b, self.ir);
        self.push32(b, f.addr);
        self.push16(b, status);
        self.pc = self.read_vector(b, 3);
        self.cyc = f.cyc + 46;
        if self.fault.take().is_some() {
            self.halted = true;
        }
    }
}
