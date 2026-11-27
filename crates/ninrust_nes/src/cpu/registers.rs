//! 6502 register file and status flag masks.

/// Carry flag.
pub const FLAG_C: u8 = 0x01;
/// Zero flag.
pub const FLAG_Z: u8 = 0x02;
/// Interrupt-disable flag.
pub const FLAG_I: u8 = 0x04;
/// Decimal flag (stored but ignored by ADC/SBC on the 2A03).
pub const FLAG_D: u8 = 0x08;
/// Break flag (exists only on pushed copies of P).
pub const FLAG_B: u8 = 0x10;
/// Unused flag (always reads as 1).
pub const FLAG_U: u8 = 0x20;
/// Overflow flag.
pub const FLAG_V: u8 = 0x40;
/// Negative flag.
pub const FLAG_N: u8 = 0x80;

/// The 6502 programmer-visible registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registers {
    /// Accumulator.
    pub a: u8,
    /// Index register X.
    pub x: u8,
    /// Index register Y.
    pub y: u8,
    /// Stack pointer (low byte; the stack lives at $0100-$01FF).
    pub sp: u8,
    /// Program counter.
    pub pc: u16,
    /// Processor status (bit 5 is kept set, bit 4 is kept clear).
    pub p: u8,
}
