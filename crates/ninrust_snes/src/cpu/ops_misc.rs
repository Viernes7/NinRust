//! Stack, transfer, flag and miscellaneous instructions.

use super::bus::CpuBus;
use super::regs::{Cpu, FLAG_C, FLAG_X};

/// Source of a push / destination of a pull.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reg {
    A,
    X,
    Y,
}

impl Cpu {
    fn is_wide(&self, reg: Reg) -> bool {
        match reg {
            Reg::A => !self.m8(),
            _ => !self.x8(),
        }
    }

    /// PHA / PHX / PHY.
    pub(super) fn push_reg<B: CpuBus>(&mut self, bus: &mut B, reg: Reg) {
        bus.idle();
        let v = match reg {
            Reg::A => self.r.a,
            Reg::X => self.r.x,
            Reg::Y => self.r.y,
        };
        if self.is_wide(reg) {
            self.push16(bus, v);
        } else {
            self.push(bus, v as u8);
        }
    }

    /// PLA / PLX / PLY.
    pub(super) fn pull_reg<B: CpuBus>(&mut self, bus: &mut B, reg: Reg) {
        bus.idle();
        bus.idle();
        let v = if self.is_wide(reg) {
            self.pull16(bus)
        } else {
            u16::from(self.pull(bus))
        };
        match reg {
            Reg::A => self.set_a_nz(v),
            Reg::X => self.set_x(v),
            Reg::Y => self.set_y(v),
        }
    }

    pub(super) fn php<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        let p = self.r.p;
        self.push(bus, p);
    }

    pub(super) fn plp<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        let p = self.pull(bus);
        self.set_p(p);
    }

    pub(super) fn phd<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        let d = self.r.d;
        self.push16_n(bus, d);
    }

    pub(super) fn pld<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        self.r.d = self.pull16_n(bus);
        self.set_nz(self.r.d, true);
    }

    pub(super) fn phb<B: CpuBus>(&mut self, bus: &mut B, bank: u8) {
        bus.idle();
        self.push(bus, bank);
    }

    pub(super) fn plb<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        self.r.db = self.pull_n(bus);
        self.set_nz(u16::from(self.r.db), false);
    }

    pub(super) fn pea<B: CpuBus>(&mut self, bus: &mut B) {
        let v = self.fetch16(bus);
        self.push16_n(bus, v);
    }

    pub(super) fn pei<B: CpuBus>(&mut self, bus: &mut B) {
        let off = self.dp_fetch(bus);
        let lo = bus.read(self.dpa(off));
        let hi = bus.read(u32::from(self.r.d.wrapping_add(off).wrapping_add(1)));
        let v = u16::from_le_bytes([lo, hi]);
        self.push16_n(bus, v);
    }

    pub(super) fn per<B: CpuBus>(&mut self, bus: &mut B) {
        let off = self.fetch16(bus);
        bus.idle();
        let v = self.r.pc.wrapping_add(off);
        self.push16_n(bus, v);
    }

    /// REP (`set = false`) / SEP (`set = true`).
    pub(super) fn rep_sep<B: CpuBus>(&mut self, bus: &mut B, set: bool) {
        let m = self.fetch(bus);
        bus.idle();
        let p = if set { self.r.p | m } else { self.r.p & !m };
        self.set_p(p);
    }

    pub(super) fn xce<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        let c = self.flag(FLAG_C);
        let was_emu = self.r.e;
        self.set_flag(FLAG_C, was_emu);
        self.r.e = c;
        if c && !was_emu {
            self.r.s = 0x0100 | (self.r.s & 0xFF);
            let p = self.r.p;
            self.set_p(p);
        }
    }

    pub(super) fn xba<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        self.r.a = self.r.a.swap_bytes();
        self.set_nz(self.r.a, false);
    }

    /// MVN (`next = true`) / MVP: moves one byte and rewinds PC until C wraps to `$FFFF`.
    pub(super) fn block_move<B: CpuBus>(&mut self, bus: &mut B, next: bool) {
        let dst = self.fetch(bus);
        let src = self.fetch(bus);
        self.r.db = dst;
        let v = bus.read((u32::from(src) << 16) | u32::from(self.r.x));
        bus.write((u32::from(dst) << 16) | u32::from(self.r.y), v);
        bus.idle();
        bus.idle();
        let step = |r: u16| {
            if next {
                r.wrapping_add(1)
            } else {
                r.wrapping_sub(1)
            }
        };
        let mask = if self.p_is_x8() { 0x00FF } else { 0xFFFF };
        self.r.x = step(self.r.x) & mask;
        self.r.y = step(self.r.y) & mask;
        self.r.a = self.r.a.wrapping_sub(1);
        if self.r.a != 0xFFFF {
            self.r.pc = self.r.pc.wrapping_sub(3);
        }
    }

    fn p_is_x8(&self) -> bool {
        self.r.p & FLAG_X != 0
    }

    /// Register transfers that keep the destination width rules.
    pub(super) fn txs(&mut self) {
        self.r.s = if self.r.e {
            0x0100 | (self.r.x & 0xFF)
        } else {
            self.r.x
        };
    }

    pub(super) fn tcs(&mut self) {
        self.r.s = if self.r.e {
            0x0100 | (self.r.a & 0xFF)
        } else {
            self.r.a
        };
    }

    pub(super) fn wai<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        bus.idle();
        self.waiting = true;
    }

    pub(super) fn stp<B: CpuBus>(&mut self, bus: &mut B) {
        bus.idle();
        bus.idle();
        bus.idle();
        self.stopped = true;
    }
}
