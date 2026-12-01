//! Addressing modes: effective-address calculation with the exact cycle pattern.

use super::bus::CpuBus;
use super::regs::Cpu;

/// Addressing modes shared by the data instructions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Imm,
    Dp,
    DpX,
    DpY,
    Abs,
    AbsX,
    AbsY,
    Long,
    LongX,
    DpInd,
    DpIndX,
    DpIndY,
    DpIndL,
    DpIndLY,
    Sr,
    SrIndY,
}

/// Addresses of the low and high byte of an operand (they differ by wrap rules).
#[derive(Clone, Copy, Debug)]
pub(super) struct Ea {
    pub lo: u32,
    pub hi: u32,
}

const MASK24: u32 = 0xFF_FFFF;

impl Cpu {
    /// X as seen by address calculation (8 bits when X = 1).
    pub(super) fn xi(&self) -> u16 {
        if self.x8() { self.r.x & 0xFF } else { self.r.x }
    }

    /// Y as seen by address calculation.
    pub(super) fn yi(&self) -> u16 {
        if self.x8() { self.r.y & 0xFF } else { self.r.y }
    }

    /// Direct-page address (bank 0); page wrap in emulation mode with DL = 0.
    pub(super) fn dpa(&self, off: u16) -> u32 {
        if self.r.e && self.r.d & 0xFF == 0 {
            u32::from((self.r.d & 0xFF00) | (off & 0xFF))
        } else {
            u32::from(self.r.d.wrapping_add(off))
        }
    }

    fn dp_ea(&self, off: u16) -> Ea {
        Ea {
            lo: self.dpa(off),
            hi: self.dpa(off.wrapping_add(1)),
        }
    }

    fn flat(addr: u32) -> Ea {
        let a = addr & MASK24;
        Ea {
            lo: a,
            hi: (a + 1) & MASK24,
        }
    }

    /// Fetches a direct-page offset, adding the DL != 0 penalty cycle.
    pub(super) fn dp_fetch<B: CpuBus>(&mut self, bus: &mut B) -> u16 {
        let off = u16::from(self.fetch(bus));
        if self.r.d & 0xFF != 0 {
            bus.idle();
        }
        off
    }

    pub(super) fn dp_read16<B: CpuBus>(&mut self, bus: &mut B, off: u16) -> u16 {
        let lo = bus.read(self.dpa(off));
        let hi = bus.read(self.dpa(off.wrapping_add(1)));
        u16::from_le_bytes([lo, hi])
    }

    fn dp_read24<B: CpuBus>(&mut self, bus: &mut B, off: u16) -> u32 {
        let at = |n: u16| u32::from(self.r.d.wrapping_add(off).wrapping_add(n));
        let (a0, a1, a2) = (at(0), at(1), at(2));
        let lo = bus.read(a0);
        let hi = bus.read(a1);
        let b = bus.read(a2);
        (u32::from(b) << 16) | u32::from(u16::from_le_bytes([lo, hi]))
    }

    fn fetch24<B: CpuBus>(&mut self, bus: &mut B) -> u32 {
        let p = self.fetch16(bus);
        let b = self.fetch(bus);
        (u32::from(b) << 16) | u32::from(p)
    }

    /// Indexed-by-register extra cycle: always for stores, 16-bit index or page cross.
    fn index_idle<B: CpuBus>(&mut self, bus: &mut B, base: u32, idx: u16, store: bool) {
        if store || !self.x8() || (base & 0xFF) + u32::from(idx) > 0xFF {
            bus.idle();
        }
    }

    /// Resolves the effective address of a (non-immediate) mode, issuing its cycles.
    pub(super) fn ea<B: CpuBus>(&mut self, bus: &mut B, mode: Mode, store: bool) -> Ea {
        let db = u32::from(self.r.db) << 16;
        match mode {
            Mode::Imm => Self::flat(0),
            Mode::Dp => {
                let off = self.dp_fetch(bus);
                self.dp_ea(off)
            }
            Mode::DpX | Mode::DpY => {
                let off = self.dp_fetch(bus);
                bus.idle();
                let idx = if mode == Mode::DpX {
                    self.xi()
                } else {
                    self.yi()
                };
                self.dp_ea(off.wrapping_add(idx))
            }
            Mode::Abs => {
                let a = self.fetch16(bus);
                Self::flat(db | u32::from(a))
            }
            Mode::AbsX | Mode::AbsY => {
                let base = db | u32::from(self.fetch16(bus));
                let idx = if mode == Mode::AbsX {
                    self.xi()
                } else {
                    self.yi()
                };
                self.index_idle(bus, base, idx, store);
                Self::flat(base + u32::from(idx))
            }
            Mode::Long => {
                let a = self.fetch24(bus);
                Self::flat(a)
            }
            Mode::LongX => {
                let a = self.fetch24(bus);
                Self::flat(a + u32::from(self.xi()))
            }
            Mode::DpInd => {
                let off = self.dp_fetch(bus);
                let p = self.dp_read16(bus, off);
                Self::flat(db | u32::from(p))
            }
            Mode::DpIndX => {
                let off = self.dp_fetch(bus);
                bus.idle();
                let p = self.dp_read16(bus, off.wrapping_add(self.xi()));
                Self::flat(db | u32::from(p))
            }
            Mode::DpIndY => {
                let off = self.dp_fetch(bus);
                let base = db | u32::from(self.dp_read16(bus, off));
                let y = self.yi();
                self.index_idle(bus, base, y, store);
                Self::flat(base + u32::from(y))
            }
            Mode::DpIndL => {
                let off = self.dp_fetch(bus);
                let a = self.dp_read24(bus, off);
                Self::flat(a)
            }
            Mode::DpIndLY => {
                let off = self.dp_fetch(bus);
                let a = self.dp_read24(bus, off);
                Self::flat(a + u32::from(self.yi()))
            }
            Mode::Sr => {
                let off = self.fetch(bus);
                bus.idle();
                self.stack_ea(off)
            }
            Mode::SrIndY => {
                let off = self.fetch(bus);
                bus.idle();
                let sp = self.stack_ea(off);
                let lo = bus.read(sp.lo);
                let hi = bus.read(sp.hi);
                bus.idle();
                let base = db | u32::from(u16::from_le_bytes([lo, hi]));
                Self::flat(base + u32::from(self.yi()))
            }
        }
    }

    /// Stack-relative address (bank 0, 16-bit wrap).
    fn stack_ea(&self, off: u8) -> Ea {
        let lo = self.r.s.wrapping_add(u16::from(off));
        Ea {
            lo: u32::from(lo),
            hi: u32::from(lo.wrapping_add(1)),
        }
    }
}
