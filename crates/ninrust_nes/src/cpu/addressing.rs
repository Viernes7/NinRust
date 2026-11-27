//! Effective-address calculation with the exact bus accesses of each mode.

use super::Cpu;
use super::bus::CpuBus;
use super::decode::{Access, Mode};

impl Cpu {
    /// Performs every cycle of an addressing mode except the final data
    /// access. Returns the effective address and whether indexing crossed a
    /// page. Indexed reads only do the dummy read when the page is crossed;
    /// stores and read-modify-write always do.
    pub(super) fn operand_addr<B: CpuBus>(
        &mut self,
        bus: &mut B,
        mode: Mode,
        access: Access,
    ) -> (u16, bool) {
        match mode {
            Mode::Imm => {
                let a = self.regs.pc;
                self.regs.pc = a.wrapping_add(1);
                (a, false)
            }
            Mode::Zp => (u16::from(self.fetch(bus)), false),
            Mode::Zpx | Mode::Zpy => {
                let z = self.fetch(bus);
                self.rd(bus, u16::from(z));
                let idx = if mode == Mode::Zpx {
                    self.regs.x
                } else {
                    self.regs.y
                };
                (u16::from(z.wrapping_add(idx)), false)
            }
            Mode::Abs => {
                let lo = self.fetch(bus);
                let hi = self.fetch(bus);
                (u16::from(hi) << 8 | u16::from(lo), false)
            }
            Mode::Abx | Mode::Aby => {
                let lo = self.fetch(bus);
                let hi = self.fetch(bus);
                let idx = if mode == Mode::Abx {
                    self.regs.x
                } else {
                    self.regs.y
                };
                self.index_page(bus, lo, hi, idx, access)
            }
            Mode::Izx => {
                let z = self.fetch(bus);
                self.rd(bus, u16::from(z));
                let p = z.wrapping_add(self.regs.x);
                let lo = self.rd(bus, u16::from(p));
                let hi = self.rd(bus, u16::from(p.wrapping_add(1)));
                (u16::from(hi) << 8 | u16::from(lo), false)
            }
            Mode::Izy => {
                let z = self.fetch(bus);
                let lo = self.rd(bus, u16::from(z));
                let hi = self.rd(bus, u16::from(z.wrapping_add(1)));
                let y = self.regs.y;
                self.index_page(bus, lo, hi, y, access)
            }
            Mode::Imp | Mode::Acc => (self.regs.pc, false),
        }
    }

    /// Adds an index to a base address, doing the un-carried dummy read when
    /// required.
    fn index_page<B: CpuBus>(
        &mut self,
        bus: &mut B,
        lo: u8,
        hi: u8,
        idx: u8,
        access: Access,
    ) -> (u16, bool) {
        let sum = u16::from(lo) + u16::from(idx);
        let crossed = sum > 0xFF;
        if crossed || access != Access::Read {
            self.rd(bus, u16::from(hi) << 8 | (sum & 0xFF));
        }
        let base = u16::from(hi) << 8 | u16::from(lo);
        (base.wrapping_add(u16::from(idx)), crossed)
    }
}
