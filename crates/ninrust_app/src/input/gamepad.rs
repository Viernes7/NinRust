//! Gamepad polling (gilrs).
//!
//! Layout: D-pad and left stick move; South = A, East = B; Select, Start;
//! left/right shoulder = L/R;
//! West = C and North = Z (Mega Drive; the pad's South/East already map to
//! Mega Drive B/A through the core). Only the first connected pad drives player 0.

use gilrs::{Axis, Button as Pad, Gilrs};
use ninrust_core::{Button, InputState};

use crate::texts;

/// Analog stick deflection that counts as a D-pad press.
pub const STICK_THRESHOLD: f32 = 0.5;

/// Gamepad subsystem; inert when gilrs cannot start.
pub struct Gamepads {
    gilrs: Option<Gilrs>,
    warning: Option<String>,
}

impl Gamepads {
    /// Starts gilrs; failure is stored as a warning, never fatal.
    pub fn new() -> Self {
        match Gilrs::new() {
            Ok(gilrs) => Self {
                gilrs: Some(gilrs),
                warning: None,
            },
            Err(e) => Self {
                gilrs: None,
                warning: Some(texts::gamepad_unavailable(&e.to_string())),
            },
        }
    }

    /// Returns the startup warning once, if there was one.
    pub fn take_warning(&mut self) -> Option<String> {
        self.warning.take()
    }

    /// Drains pending events and reads the first connected pad (player 0).
    pub fn poll(&mut self) -> InputState {
        let mut state = InputState::new();
        let Some(gilrs) = self.gilrs.as_mut() else {
            return state;
        };
        while gilrs.next_event().is_some() {}
        let Some((_, pad)) = gilrs.gamepads().next() else {
            return state;
        };
        let (up, down, left, right) =
            stick_to_dpad(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY));
        let pairs = [
            (Button::Up, up || pad.is_pressed(Pad::DPadUp)),
            (Button::Down, down || pad.is_pressed(Pad::DPadDown)),
            (Button::Left, left || pad.is_pressed(Pad::DPadLeft)),
            (Button::Right, right || pad.is_pressed(Pad::DPadRight)),
            (Button::A, pad.is_pressed(Pad::South)),
            (Button::B, pad.is_pressed(Pad::East)),
            (Button::Select, pad.is_pressed(Pad::Select)),
            (Button::Start, pad.is_pressed(Pad::Start)),
            (Button::L, pad.is_pressed(Pad::LeftTrigger)),
            (Button::R, pad.is_pressed(Pad::RightTrigger)),
            (Button::C, pad.is_pressed(Pad::West)),
            (Button::Z, pad.is_pressed(Pad::North)),
        ];
        for (button, down) in pairs {
            state.set(0, button, down);
        }
        state
    }
}

impl Default for Gamepads {
    fn default() -> Self {
        Self::new()
    }
}

/// Converts stick axes (y positive = up) to `(up, down, left, right)`.
pub fn stick_to_dpad(x: f32, y: f32) -> (bool, bool, bool, bool) {
    (
        y >= STICK_THRESHOLD,
        y <= -STICK_THRESHOLD,
        x <= -STICK_THRESHOLD,
        x >= STICK_THRESHOLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_threshold() {
        assert_eq!(stick_to_dpad(0.0, 0.0), (false, false, false, false));
        assert_eq!(stick_to_dpad(0.49, 0.49), (false, false, false, false));
        assert_eq!(stick_to_dpad(0.0, 0.5), (true, false, false, false));
        assert_eq!(stick_to_dpad(-0.9, -0.9), (false, true, true, false));
        assert_eq!(stick_to_dpad(1.0, 0.0), (false, false, false, true));
    }
}
