//! Processor modes, status register bits and condition codes.

/// Negative flag.
pub const FLAG_N: u32 = 1 << 31;
/// Zero flag.
pub const FLAG_Z: u32 = 1 << 30;
/// Carry flag.
pub const FLAG_C: u32 = 1 << 29;
/// Overflow flag.
pub const FLAG_V: u32 = 1 << 28;
/// IRQ disable.
pub const FLAG_I: u32 = 1 << 7;
/// FIQ disable.
pub const FLAG_F: u32 = 1 << 6;
/// Thumb state.
pub const FLAG_T: u32 = 1 << 5;

/// Processor mode (CPSR bits 0..=4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// User.
    User = 0x10,
    /// Fast interrupt.
    Fiq = 0x11,
    /// Interrupt.
    Irq = 0x12,
    /// Supervisor.
    Svc = 0x13,
    /// Abort.
    Abt = 0x17,
    /// Undefined.
    Und = 0x1B,
    /// System.
    Sys = 0x1F,
}

impl Mode {
    /// Decode the mode bits; invalid patterns give `None`.
    pub fn from_bits(bits: u32) -> Option<Mode> {
        Some(match bits & 0x1F {
            0x10 => Mode::User,
            0x11 => Mode::Fiq,
            0x12 => Mode::Irq,
            0x13 => Mode::Svc,
            0x17 => Mode::Abt,
            0x1B => Mode::Und,
            0x1F => Mode::Sys,
            _ => return None,
        })
    }
}

/// Register bank index of a mode (User/System share bank 0; invalid maps to 0).
pub(crate) fn bank_index(bits: u32) -> usize {
    match bits & 0x1F {
        0x11 => 1,
        0x12 => 2,
        0x13 => 3,
        0x17 => 4,
        0x1B => 5,
        _ => 0,
    }
}

/// Evaluate an ARM condition field against CPSR flags.
pub(crate) fn condition_passed(cpsr: u32, cond: u32) -> bool {
    let n = cpsr & FLAG_N != 0;
    let z = cpsr & FLAG_Z != 0;
    let c = cpsr & FLAG_C != 0;
    let v = cpsr & FLAG_V != 0;
    match cond & 0xF {
        0 => z,
        1 => !z,
        2 => c,
        3 => !c,
        4 => n,
        5 => !n,
        6 => v,
        7 => !v,
        8 => c && !z,
        9 => !c || z,
        10 => n == v,
        11 => n != v,
        12 => !z && n == v,
        13 => z || n != v,
        14 => true,
        _ => false,
    }
}
