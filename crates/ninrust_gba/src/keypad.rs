//! Keypad: KEYINPUT (0x130, read-only, active low) and KEYCNT (0x132).

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

const KEY_MASK: u16 = 0x03FF;

/// Key state and interrupt control.
#[derive(Clone, Debug, Default)]
pub struct Keypad {
    pressed: u16,
    keycnt: u16,
}

impl Keypad {
    /// Creates a keypad with nothing pressed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the pressed keys (1 = pressed; bits 0-9 = A, B, Select, Start,
    /// Right, Left, Up, Down, R, L).
    pub fn set_pressed(&mut self, mask: u16) {
        self.pressed = mask & KEY_MASK;
    }

    /// True when KEYCNT requests an interrupt for the current key state.
    pub fn irq_condition(&self) -> bool {
        if self.keycnt & 0x4000 == 0 {
            return false;
        }
        let sel = self.keycnt & KEY_MASK;
        if self.keycnt & 0x8000 == 0 {
            self.pressed & sel != 0
        } else {
            sel != 0 && self.pressed & sel == sel
        }
    }

    /// Reads a halfword register (offset from 0x04000000).
    pub fn read_io16(&self, offset: u32) -> u16 {
        match offset & !1 {
            0x130 => !self.pressed & KEY_MASK,
            0x132 => self.keycnt,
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

    /// Writes a halfword register (KEYINPUT is read-only).
    pub fn write_io16(&mut self, offset: u32, value: u16) {
        if offset & !1 == 0x132 {
            self.keycnt = value & 0xC3FF;
        }
    }

    /// Writes a byte register (merged into the halfword).
    pub fn write_io8(&mut self, offset: u32, value: u8) {
        let base = offset & !1;
        let shift = (offset & 1) * 8;
        let cur = self.read_io16(base);
        self.write_io16(base, (cur & !(0xFF << shift)) | (u16::from(value) << shift));
    }

    /// Serializes the key state and KEYCNT.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u16(self.pressed);
        w.write_u16(self.keycnt);
    }

    /// Restores the key state and KEYCNT.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.pressed = r.read_u16()? & KEY_MASK;
        self.keycnt = r.read_u16()? & 0xC3FF;
        Ok(())
    }
}

#[cfg(test)]
#[path = "keypad_tests.rs"]
mod tests;
