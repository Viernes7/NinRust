//! One controller port: 3-button and 6-button pad protocol (decision R9/R10).

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// 68000 cycles without a TH rising edge after which the 6-button counter
/// restarts (about 1.5 ms, 24 lines of 3420 MCLK).
pub const SIX_BUTTON_TIMEOUT_CYCLES: u32 = 24 * 3420 / 7;

/// Button mask bits (1 = pressed).
pub mod button {
    /// Up.
    pub const UP: u16 = 1 << 0;
    /// Down.
    pub const DOWN: u16 = 1 << 1;
    /// Left.
    pub const LEFT: u16 = 1 << 2;
    /// Right.
    pub const RIGHT: u16 = 1 << 3;
    /// Button B.
    pub const B: u16 = 1 << 4;
    /// Button C.
    pub const C: u16 = 1 << 5;
    /// Button A.
    pub const A: u16 = 1 << 6;
    /// Start.
    pub const START: u16 = 1 << 7;
    /// Button X (6-button pad).
    pub const X: u16 = 1 << 8;
    /// Button Y (6-button pad).
    pub const Y: u16 = 1 << 9;
    /// Button Z (6-button pad).
    pub const Z: u16 = 1 << 10;
    /// Mode (6-button pad).
    pub const MODE: u16 = 1 << 11;
}

/// State of one controller port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pad {
    pub(crate) six_button: bool,
    pub(crate) buttons: u16,
    pub(crate) data: u8,
    pub(crate) ctrl: u8,
    /// TH rising edges seen since the last reset (capped at 4).
    pub(crate) counter: u8,
    /// 68000 cycles since the last rising edge.
    pub(crate) idle: u32,
}

impl Pad {
    /// Creates a pad; a six-button pad answers the extended protocol.
    pub fn new(six_button: bool) -> Self {
        Self {
            six_button,
            data: 0,
            ..Self::default()
        }
    }

    fn th(&self) -> bool {
        self.ctrl & 0x40 == 0 || self.data & 0x40 != 0
    }

    fn after_change(&mut self, old_th: bool) {
        if !old_th && self.th() {
            self.counter = (self.counter + 1).min(4);
            self.idle = 0;
        }
    }

    /// Writes the data register.
    pub fn write_data(&mut self, value: u8) {
        let old = self.th();
        self.data = value;
        self.after_change(old);
    }

    /// Writes the control register.
    pub fn write_ctrl(&mut self, value: u8) {
        let old = self.th();
        self.ctrl = value;
        self.after_change(old);
    }

    /// Reads the control register.
    pub fn read_ctrl(&self) -> u8 {
        self.ctrl
    }

    /// Advances the six-button timeout.
    pub fn tick(&mut self, cycles: u32) {
        if self.counter != 0 {
            self.idle = self.idle.saturating_add(cycles);
            if self.idle >= SIX_BUTTON_TIMEOUT_CYCLES {
                self.counter = 0;
                self.idle = 0;
            }
        }
    }

    /// Level seen on the pins (1 = high) before merging with output latches.
    fn pins(&self) -> u8 {
        let b = self.buttons;
        let rel = |m: u16| u8::from(b & m == 0);
        let dirs = rel(button::UP)
            | rel(button::DOWN) << 1
            | rel(button::LEFT) << 2
            | rel(button::RIGHT) << 3;
        let six = self.six_button;
        if self.th() {
            if six && self.counter == 4 {
                let low = rel(button::Z)
                    | rel(button::Y) << 1
                    | rel(button::X) << 2
                    | rel(button::MODE) << 3;
                0x40 | rel(button::C) << 5 | rel(button::B) << 4 | low
            } else {
                0x40 | rel(button::C) << 5 | rel(button::B) << 4 | dirs
            }
        } else {
            let top = rel(button::START) << 5 | rel(button::A) << 4;
            let low = match (six, self.counter) {
                (true, 3) => 0,
                (true, 4) => 0x0F,
                _ => dirs & 0x03,
            };
            top | low
        }
    }

    /// Reads the data register (output pins return their latch).
    pub fn read_data(&self) -> u8 {
        ((self.data & self.ctrl) | (self.pins() & !self.ctrl)) & 0x7F
    }

    /// Serialises the pad.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.six_button);
        w.write_u16(self.buttons);
        w.write_u8(self.data);
        w.write_u8(self.ctrl);
        w.write_u8(self.counter);
        w.write_u32(self.idle);
    }

    /// Restores the pad.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.six_button = r.read_bool()?;
        self.buttons = r.read_u16()?;
        self.data = r.read_u8()?;
        self.ctrl = r.read_u8()?;
        self.counter = r.read_u8()?;
        self.idle = r.read_u32()?;
        Ok(())
    }
}
