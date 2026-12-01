//! Two standard NES controllers behind $4016/$4017, plus an optional Four Score.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{Button, InputState};

use crate::joypad_fourscore::FourScore;

/// Shift-register order: bit 0 = A ... bit 7 = Right.
const ORDER: [Button; 8] = [
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
];

/// The two controller ports.
#[derive(Debug, Clone, Default)]
pub struct Joypads {
    strobe: bool,
    buttons: [u8; 2],
    shift: [u8; 2],
    reads: [u8; 2],
    four: FourScore,
}

pub(crate) fn pack(input: &InputState, player: usize) -> u8 {
    ORDER.iter().enumerate().fold(0, |acc, (i, b)| {
        acc | (u8::from(input.is_pressed(player, *b)) << i)
    })
}

impl Joypads {
    /// Creates idle controllers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the held buttons (players 0 and 1).
    pub fn set_input(&mut self, input: &InputState) {
        self.buttons = [pack(input, 0), pack(input, 1)];
        self.four.set_input(input);
        if self.strobe {
            self.latch();
        }
    }

    /// Plugs a Four Score into both ports (only for games that declare it).
    pub fn set_four_score(&mut self, enabled: bool) {
        self.four.enabled = enabled;
    }

    fn latch(&mut self) {
        self.shift = self.buttons;
        self.reads = [0; 2];
        self.four.latch();
    }

    /// Handles a $4016 write (bit 0 = strobe).
    pub fn write_strobe(&mut self, value: u8) {
        self.strobe = value & 1 != 0;
        if self.strobe {
            self.latch();
        }
    }

    /// Serial read of `port` (0 or 1): bit 0 of the result is the data bit.
    pub fn read(&mut self, port: usize) -> u8 {
        let p = port & 1;
        if self.four.enabled && !self.strobe {
            return self.four.read(p, self.shift[p]);
        }
        if self.strobe {
            return self.buttons[p] & 1;
        }
        if self.reads[p] >= 8 {
            return 1;
        }
        let bit = (self.shift[p] >> self.reads[p]) & 1;
        self.reads[p] += 1;
        bit
    }

    /// Serializes the controller state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.strobe);
        for p in 0..2 {
            w.write_u8(self.buttons[p]);
            w.write_u8(self.shift[p]);
            w.write_u8(self.reads[p]);
        }
        self.four.save_state(w);
    }

    /// Restores the state written by [`Joypads::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.strobe = r.read_bool()?;
        for p in 0..2 {
            self.buttons[p] = r.read_u8()?;
            self.shift[p] = r.read_u8()?;
            self.reads[p] = r.read_u8()?.min(8);
        }
        self.four.load_state(r)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> InputState {
        let mut i = InputState::new();
        i.press(0, Button::A);
        i.press(0, Button::Start);
        i.press(0, Button::Up);
        i.press(0, Button::Down);
        i.press(1, Button::Right);
        i
    }

    fn strobe(j: &mut Joypads) {
        j.write_strobe(1);
        j.write_strobe(0);
    }

    #[test]
    fn serial_order() {
        let mut j = Joypads::new();
        j.set_input(&input());
        strobe(&mut j);
        let bits: Vec<u8> = (0..8).map(|_| j.read(0)).collect();
        assert_eq!(bits, [1, 0, 0, 1, 1, 1, 0, 0]);
        let bits: Vec<u8> = (0..8).map(|_| j.read(1)).collect();
        assert_eq!(bits, [0, 0, 0, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn returns_one_after_eight_reads() {
        let mut j = Joypads::new();
        strobe(&mut j);
        for _ in 0..8 {
            assert_eq!(j.read(0), 0);
        }
        assert_eq!(j.read(0), 1);
        assert_eq!(j.read(0), 1);
    }

    #[test]
    fn strobe_high_returns_a() {
        let mut j = Joypads::new();
        j.set_input(&input());
        j.write_strobe(1);
        assert_eq!(j.read(0), 1);
        assert_eq!(j.read(0), 1);
        assert_eq!(j.read(1), 0);
    }

    #[test]
    fn state_round_trip() {
        let mut j = Joypads::new();
        j.set_input(&input());
        strobe(&mut j);
        j.read(0);
        j.read(0);
        let mut w = StateWriter::new();
        j.save_state(&mut w);
        let bytes = w.into_bytes();
        let mut k = Joypads::new();
        assert!(k.load_state(&mut StateReader::new(&bytes)).is_ok());
        assert_eq!(k.read(0), j.read(0));
        assert_eq!(k.read(0), j.read(0));
    }
}
