//! Interrupt controller: IE (0x200), IF (0x202) and IME (0x208).
//!
//! WAITCNT (0x204) and HALTCNT (0x301) belong to the bus, not to this module.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// VBlank interrupt bit.
pub const IRQ_VBLANK: u16 = 1 << 0;
/// HBlank interrupt bit.
pub const IRQ_HBLANK: u16 = 1 << 1;
/// VCount match interrupt bit.
pub const IRQ_VCOUNT: u16 = 1 << 2;
/// Timer 0 overflow interrupt bit (timers 1..3 are the next bits).
pub const IRQ_TIMER0: u16 = 1 << 3;
/// Timer 1 overflow interrupt bit.
pub const IRQ_TIMER1: u16 = 1 << 4;
/// Timer 2 overflow interrupt bit.
pub const IRQ_TIMER2: u16 = 1 << 5;
/// Timer 3 overflow interrupt bit.
pub const IRQ_TIMER3: u16 = 1 << 6;
/// Serial communication interrupt bit.
pub const IRQ_SERIAL: u16 = 1 << 7;
/// DMA 0 completion interrupt bit.
pub const IRQ_DMA0: u16 = 1 << 8;
/// DMA 1 completion interrupt bit.
pub const IRQ_DMA1: u16 = 1 << 9;
/// DMA 2 completion interrupt bit.
pub const IRQ_DMA2: u16 = 1 << 10;
/// DMA 3 completion interrupt bit.
pub const IRQ_DMA3: u16 = 1 << 11;
/// Keypad interrupt bit.
pub const IRQ_KEYPAD: u16 = 1 << 12;
/// Game Pak interrupt bit.
pub const IRQ_GAMEPAK: u16 = 1 << 13;

const IRQ_MASK: u16 = 0x3FFF;

/// IE / IF / IME registers.
#[derive(Clone, Debug, Default)]
pub struct Irq {
    ie: u16,
    if_: u16,
    ime: bool,
}

impl Irq {
    /// Creates the controller with everything disabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Interrupt enable register.
    pub fn ie(&self) -> u16 {
        self.ie
    }

    /// Interrupt request flags.
    pub fn if_(&self) -> u16 {
        self.if_
    }

    /// Master enable.
    pub fn ime(&self) -> bool {
        self.ime
    }

    /// Raises the given request bits (IRQ_* constants).
    pub fn request(&mut self, bits: u16) {
        self.if_ |= bits & IRQ_MASK;
    }

    /// True when the CPU must see its IRQ line asserted: IME && (IE & IF) != 0.
    pub fn pending(&self) -> bool {
        self.ime && self.ie & self.if_ != 0
    }

    /// True when Halt must end (IE & IF != 0), regardless of IME.
    pub fn wake(&self) -> bool {
        self.ie & self.if_ != 0
    }

    /// Reads a halfword register (offset from 0x04000000).
    pub fn read_io16(&self, offset: u32) -> u16 {
        match offset & !1 {
            0x200 => self.ie,
            0x202 => self.if_,
            0x208 => u16::from(self.ime),
            _ => 0,
        }
    }

    /// Reads a byte register.
    pub fn read_io8(&self, offset: u32) -> u8 {
        let v = self.read_io16(offset);
        if offset & 1 == 0 {
            v as u8
        } else {
            (v >> 8) as u8
        }
    }

    /// Writes a halfword register; IF acknowledges (clears) the written bits.
    pub fn write_io16(&mut self, offset: u32, value: u16) {
        match offset & !1 {
            0x200 => self.ie = value & IRQ_MASK,
            0x202 => self.if_ &= !value,
            0x208 => self.ime = value & 1 != 0,
            _ => {}
        }
    }

    /// Writes a byte register (merged into the halfword; IF byte writes only
    /// acknowledge the bits of that byte).
    pub fn write_io8(&mut self, offset: u32, value: u8) {
        let base = offset & !1;
        let shift = (offset & 1) * 8;
        if base == 0x202 {
            self.if_ &= !(u16::from(value) << shift);
            return;
        }
        let cur = self.read_io16(base);
        let merged = (cur & !(0xFF << shift)) | (u16::from(value) << shift);
        self.write_io16(base, merged);
    }

    /// Serializes the registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u16(self.ie);
        w.write_u16(self.if_);
        w.write_bool(self.ime);
    }

    /// Restores the registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ie = r.read_u16()? & IRQ_MASK;
        self.if_ = r.read_u16()? & IRQ_MASK;
        self.ime = r.read_bool()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "irq_tests.rs"]
mod tests;
