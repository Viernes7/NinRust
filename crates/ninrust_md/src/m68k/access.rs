//! Bus access primitives with cycle accounting, stack helpers and exception requests.

use super::sr::{S_BIT, Sz};
use super::{Bus, Fault, M68k, Pending};

impl M68k {
    /// Records a fault for an odd-address word access; returns whether the access may proceed.
    fn check_access(&mut self, addr: u32, read: bool, program: bool) -> bool {
        if self.fault.is_some() {
            return false;
        }
        if addr & 1 != 0 {
            let pc = if program {
                addr.wrapping_sub(4)
            } else {
                self.pc.wrapping_sub(2)
            };
            self.fault = Some(Fault {
                addr,
                read,
                program,
                pc,
                cyc: self.cyc,
            });
            return false;
        }
        self.cyc += 4;
        true
    }

    /// Reads a 16-bit word (data space).
    pub(crate) fn rd16(&mut self, b: Bus, addr: u32) -> u16 {
        if self.check_access(addr, true, false) {
            b.read16(addr & 0xFF_FFFF)
        } else {
            0
        }
    }

    /// Writes a 16-bit word.
    pub(crate) fn wr16(&mut self, b: Bus, addr: u32, v: u16) {
        if self.check_access(addr, false, false) {
            b.write16(addr & 0xFF_FFFF, v);
        }
    }

    /// Reads a byte.
    pub(crate) fn rd8(&mut self, b: Bus, addr: u32) -> u8 {
        if self.fault.is_some() {
            return 0;
        }
        self.cyc += 4;
        b.read8(addr & 0xFF_FFFF)
    }

    /// Writes a byte.
    pub(crate) fn wr8(&mut self, b: Bus, addr: u32, v: u8) {
        if self.fault.is_some() {
            return;
        }
        self.cyc += 4;
        b.write8(addr & 0xFF_FFFF, v);
    }

    /// Fetches the next instruction word and advances the PC.
    pub(crate) fn fetch16(&mut self, b: Bus) -> u16 {
        let addr = self.pc;
        self.pc = self.pc.wrapping_add(2);
        if self.check_access(addr, true, true) {
            b.read16(addr & 0xFF_FFFF)
        } else {
            0
        }
    }

    /// Fetches a 32-bit immediate (high word first).
    pub(crate) fn fetch32(&mut self, b: Bus) -> u32 {
        let hi = u32::from(self.fetch16(b));
        (hi << 16) | u32::from(self.fetch16(b))
    }

    /// Reads a value of the given size (long: high word first).
    pub(crate) fn read(&mut self, b: Bus, addr: u32, sz: Sz) -> u32 {
        match sz {
            Sz::B => u32::from(self.rd8(b, addr)),
            Sz::W => u32::from(self.rd16(b, addr)),
            Sz::L => {
                let hi = u32::from(self.rd16(b, addr));
                (hi << 16) | u32::from(self.rd16(b, addr.wrapping_add(2)))
            }
        }
    }

    /// Writes a value of the given size; `low_first` selects the `-(An)` order.
    pub(crate) fn write(&mut self, b: Bus, addr: u32, sz: Sz, v: u32, low_first: bool) {
        match sz {
            Sz::B => self.wr8(b, addr, v as u8),
            Sz::W => self.wr16(b, addr, v as u16),
            Sz::L => {
                let (hi, lo) = ((v >> 16) as u16, v as u16);
                if low_first {
                    self.wr16(b, addr.wrapping_add(2), lo);
                    self.wr16(b, addr, hi);
                } else {
                    self.wr16(b, addr, hi);
                    self.wr16(b, addr.wrapping_add(2), lo);
                }
            }
        }
    }

    /// Pushes a word on the active stack.
    pub(crate) fn push16(&mut self, b: Bus, v: u16) {
        let sp = self.ar(7).wrapping_sub(2);
        self.set_ar(7, sp);
        self.wr16(b, sp, v);
    }

    /// Pushes a long on the active stack.
    pub(crate) fn push32(&mut self, b: Bus, v: u32) {
        let sp = self.ar(7).wrapping_sub(4);
        self.set_ar(7, sp);
        self.write(b, sp, Sz::L, v, false);
    }

    /// Pops a word from the active stack.
    pub(crate) fn pop16(&mut self, b: Bus) -> u16 {
        let sp = self.ar(7);
        self.set_ar(7, sp.wrapping_add(2));
        self.rd16(b, sp)
    }

    /// Pops a long from the active stack.
    pub(crate) fn pop32(&mut self, b: Bus) -> u32 {
        let sp = self.ar(7);
        self.set_ar(7, sp.wrapping_add(4));
        self.read(b, sp, Sz::L)
    }

    /// Requests an exception once the current instruction ends.
    pub(crate) fn raise(&mut self, vec: u32, pc: u32, idle: u32) {
        if self.pending.is_none() {
            self.pending = Some(Pending { vec, pc, idle });
        }
    }

    /// Raises the illegal instruction exception.
    pub(crate) fn illegal(&mut self) {
        let pc = self.pc_start;
        self.raise(4, pc, 10);
    }

    /// Raises a privilege violation when running in user mode.
    pub(crate) fn privileged(&mut self) -> bool {
        if self.sr & S_BIT == 0 {
            let pc = self.pc_start;
            self.raise(8, pc, 10);
            return false;
        }
        true
    }
}
