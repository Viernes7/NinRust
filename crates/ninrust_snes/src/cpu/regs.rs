//! Register file, flags and basic accessors of the 65C816.

use super::bus::CpuBus;

/// Carry flag.
pub const FLAG_C: u8 = 0x01;
/// Zero flag.
pub const FLAG_Z: u8 = 0x02;
/// IRQ disable flag.
pub const FLAG_I: u8 = 0x04;
/// Decimal mode flag.
pub const FLAG_D: u8 = 0x08;
/// Index register width flag (1 = 8 bit); break flag in emulation mode.
pub const FLAG_X: u8 = 0x10;
/// Accumulator width flag (1 = 8 bit).
pub const FLAG_M: u8 = 0x20;
/// Overflow flag.
pub const FLAG_V: u8 = 0x40;
/// Negative flag.
pub const FLAG_N: u8 = 0x80;

/// Programmer-visible registers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regs {
    /// Accumulator C (B is the high byte).
    pub a: u16,
    /// Index register X.
    pub x: u16,
    /// Index register Y.
    pub y: u16,
    /// Stack pointer.
    pub s: u16,
    /// Direct page register.
    pub d: u16,
    /// Data bank register.
    pub db: u8,
    /// Program bank register.
    pub pb: u8,
    /// Program counter (inside the program bank).
    pub pc: u16,
    /// Processor status (N V M X D I Z C).
    pub p: u8,
    /// Emulation mode flag.
    pub e: bool,
}

/// WDC 65C816 core. Time is counted by the bus, one call per cycle.
#[derive(Clone, Debug)]
pub struct Cpu {
    pub(super) r: Regs,
    pub(super) waiting: bool,
    pub(super) stopped: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    /// Creates a CPU in its power-on state (emulation mode).
    pub fn new() -> Self {
        Self {
            r: Regs {
                s: 0x01FF,
                p: FLAG_M | FLAG_X | FLAG_I,
                e: true,
                ..Regs::default()
            },
            waiting: false,
            stopped: false,
        }
    }

    /// Performs the RESET sequence: emulation mode, vector at `$FFFC`.
    pub fn reset<B: CpuBus>(&mut self, bus: &mut B) {
        self.r.e = true;
        self.r.p = (self.r.p | FLAG_M | FLAG_X | FLAG_I) & !FLAG_D;
        self.r.d = 0;
        self.r.db = 0;
        self.r.pb = 0;
        self.r.s = 0x0100 | (self.r.s & 0xFF);
        self.r.x &= 0xFF;
        self.r.y &= 0xFF;
        self.waiting = false;
        self.stopped = false;
        bus.idle();
        bus.idle();
        let lo = bus.read(0xFFFC);
        let hi = bus.read(0xFFFD);
        self.r.pc = u16::from_le_bytes([lo, hi]);
    }

    /// Current registers.
    pub fn regs(&self) -> &Regs {
        &self.r
    }

    /// Replaces the registers (used by tests).
    pub fn set_regs(&mut self, regs: Regs) {
        self.r = regs;
    }

    /// True while a `WAI` is waiting for an interrupt.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// True after `STP` until the next reset.
    pub fn stopped(&self) -> bool {
        self.stopped
    }

    pub(super) fn flag(&self, f: u8) -> bool {
        self.r.p & f != 0
    }

    pub(super) fn set_flag(&mut self, f: u8, on: bool) {
        if on {
            self.r.p |= f;
        } else {
            self.r.p &= !f;
        }
    }

    /// True when the accumulator is 8 bits wide.
    pub(super) fn m8(&self) -> bool {
        self.r.p & FLAG_M != 0
    }

    /// True when the index registers are 8 bits wide.
    pub(super) fn x8(&self) -> bool {
        self.r.p & FLAG_X != 0
    }

    /// Writes P applying the mode rules (forced M/X in emulation, X/Y high bytes cleared).
    pub(super) fn set_p(&mut self, v: u8) {
        self.r.p = if self.r.e { v | FLAG_M | FLAG_X } else { v };
        if self.x8() {
            self.r.x &= 0xFF;
            self.r.y &= 0xFF;
        }
    }

    /// Sets N and Z from a value of the given width.
    pub(super) fn set_nz(&mut self, v: u16, wide: bool) {
        let (neg, zero) = if wide {
            (v & 0x8000 != 0, v == 0)
        } else {
            (v & 0x80 != 0, v & 0xFF == 0)
        };
        self.set_flag(FLAG_N, neg);
        self.set_flag(FLAG_Z, zero);
    }

    /// Writes the accumulator honouring its width (B is kept in 8-bit mode).
    pub(super) fn set_a(&mut self, v: u16, wide: bool) {
        self.r.a = if wide {
            v
        } else {
            (self.r.a & 0xFF00) | (v & 0xFF)
        };
    }

    /// Writes A and updates N/Z according to M.
    pub(super) fn set_a_nz(&mut self, v: u16) {
        let wide = !self.m8();
        self.set_a(v, wide);
        self.set_nz(v, wide);
    }

    /// Writes X honouring its width and updates N/Z.
    pub(super) fn set_x(&mut self, v: u16) {
        let wide = !self.x8();
        self.r.x = if wide { v } else { v & 0xFF };
        self.set_nz(self.r.x, wide);
    }

    /// Writes Y honouring its width and updates N/Z.
    pub(super) fn set_y(&mut self, v: u16) {
        let wide = !self.x8();
        self.r.y = if wide { v } else { v & 0xFF };
        self.set_nz(self.r.y, wide);
    }
}
