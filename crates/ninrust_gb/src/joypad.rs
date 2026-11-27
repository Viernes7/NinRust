//! Joypad register P1 (0xFF00).

use ninrust_core::{Button, CoreResult, InputState, StateReader, StateWriter};

/// Game Boy joypad matrix.
#[derive(Debug, Clone)]
pub struct Joypad {
    /// Select bits 5..4 as written (0 = line selected).
    select: u8,
    /// Pressed buttons, active high: bits 0..3 d-pad, bits 4..7 buttons.
    pressed: u8,
}

impl Default for Joypad {
    fn default() -> Self {
        Self::new()
    }
}

impl Joypad {
    /// Creates a joypad with nothing selected or pressed.
    pub fn new() -> Self {
        Self {
            select: 0x30,
            pressed: 0,
        }
    }

    /// Active-low lower nibble for the current selection.
    fn nibble(&self) -> u8 {
        let mut lines = 0;
        if self.select & 0x10 == 0 {
            lines |= self.pressed & 0x0F;
        }
        if self.select & 0x20 == 0 {
            lines |= self.pressed >> 4;
        }
        !lines & 0x0F
    }

    /// Reads P1.
    pub fn read(&self) -> u8 {
        0xC0 | self.select | self.nibble()
    }

    /// Writes P1; returns `true` if a selected line fell (JOYPAD interrupt).
    pub fn write(&mut self, value: u8) -> bool {
        let before = self.nibble();
        self.select = value & 0x30;
        before & !self.nibble() != 0
    }

    /// Latches player 0 input; returns `true` if a selected line fell.
    pub fn set_input(&mut self, input: &InputState) -> bool {
        let map = [
            Button::Right,
            Button::Left,
            Button::Up,
            Button::Down,
            Button::A,
            Button::B,
            Button::Select,
            Button::Start,
        ];
        let mut pressed = 0u8;
        for (i, b) in map.iter().enumerate() {
            if input.is_pressed(0, *b) {
                pressed |= 1 << i;
            }
        }
        let before = self.nibble();
        self.pressed = pressed;
        before & !self.nibble() != 0
    }

    /// Serializes the joypad state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.select);
        w.write_u8(self.pressed);
    }

    /// Restores the joypad state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.select = r.read_u8()? & 0x30;
        self.pressed = r.read_u8()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_matrix_and_active_low() {
        let mut j = Joypad::new();
        let mut input = InputState::new();
        input.press(0, Button::A);
        input.press(0, Button::Down);
        j.set_input(&input);
        assert_eq!(j.read(), 0xFF);
        j.write(0x20); // d-pad selected
        assert_eq!(j.read(), 0xE7);
        j.write(0x10); // buttons selected
        assert_eq!(j.read(), 0xDE);
        j.write(0x00); // both
        assert_eq!(j.read(), 0xC6);
        j.write(0x30);
        assert_eq!(j.read(), 0xFF);
    }

    #[test]
    fn irq_on_press_of_selected_line() {
        let mut j = Joypad::new();
        let mut input = InputState::new();
        input.press(0, Button::Start);
        assert!(!j.set_input(&input));
        assert!(j.write(0x10));
        input.release(0, Button::Start);
        assert!(!j.set_input(&input));
        input.press(0, Button::B);
        assert!(j.set_input(&input));
    }
}
