//! Controller buttons and per-frame input state.

/// Number of supported players.
pub const MAX_PLAYERS: usize = 4;

/// A logical controller button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// D-pad up.
    Up,
    /// D-pad down.
    Down,
    /// D-pad left.
    Left,
    /// D-pad right.
    Right,
    /// Face button A.
    A,
    /// Face button B.
    B,
    /// Face button C.
    C,
    /// Face button X.
    X,
    /// Face button Y.
    Y,
    /// Face button Z.
    Z,
    /// Left shoulder.
    L,
    /// Right shoulder.
    R,
    /// Select button.
    Select,
    /// Start button.
    Start,
    /// Mode button.
    Mode,
}

impl Button {
    /// All buttons, in bit order.
    pub const ALL: [Button; 15] = [
        Button::Up,
        Button::Down,
        Button::Left,
        Button::Right,
        Button::A,
        Button::B,
        Button::C,
        Button::X,
        Button::Y,
        Button::Z,
        Button::L,
        Button::R,
        Button::Select,
        Button::Start,
        Button::Mode,
    ];

    /// Bit mask of this button inside a player mask (`1 << index`).
    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }

    /// Human readable name.
    pub fn name(self) -> &'static str {
        match self {
            Button::Up => "Up",
            Button::Down => "Down",
            Button::Left => "Left",
            Button::Right => "Right",
            Button::A => "A",
            Button::B => "B",
            Button::C => "C",
            Button::X => "X",
            Button::Y => "Y",
            Button::Z => "Z",
            Button::L => "L",
            Button::R => "R",
            Button::Select => "Select",
            Button::Start => "Start",
            Button::Mode => "Mode",
        }
    }
}

/// Pointer (light gun) state for one frame.
///
/// Coordinates are pixels of the core's output image. The default value is
/// "off screen, no buttons".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PointerState {
    /// Horizontal position in image pixels.
    pub x: u16,
    /// Vertical position in image pixels.
    pub y: u16,
    /// Whether the pointer is inside the image.
    pub on_screen: bool,
    /// Whether the trigger is held.
    pub trigger: bool,
    /// Whether the gun's start button is held.
    pub start: bool,
}

/// Pressed buttons of every player for one frame, plus the pointer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputState {
    players: [u16; MAX_PLAYERS],
    pointer: PointerState,
}

impl InputState {
    /// Creates a state with no buttons pressed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Presses a button. Out-of-range players are ignored.
    pub fn press(&mut self, player: usize, b: Button) {
        self.set(player, b, true);
    }

    /// Releases a button. Out-of-range players are ignored.
    pub fn release(&mut self, player: usize, b: Button) {
        self.set(player, b, false);
    }

    /// Sets a button state. Out-of-range players are ignored.
    pub fn set(&mut self, player: usize, b: Button, pressed: bool) {
        if let Some(m) = self.players.get_mut(player) {
            if pressed {
                *m |= b.bit();
            } else {
                *m &= !b.bit();
            }
        }
    }

    /// Returns whether a button is pressed (false for invalid players).
    pub fn is_pressed(&self, player: usize, b: Button) -> bool {
        self.mask(player) & b.bit() != 0
    }

    /// Returns the button mask of a player (0 for invalid players).
    pub fn mask(&self, player: usize) -> u16 {
        self.players.get(player).copied().unwrap_or(0)
    }

    /// Replaces the button mask of a player. Invalid players are ignored.
    pub fn set_mask(&mut self, player: usize, mask: u16) {
        if let Some(m) = self.players.get_mut(player) {
            *m = mask;
        }
    }

    /// Returns the pointer state.
    pub fn pointer(&self) -> PointerState {
        self.pointer
    }

    /// Replaces the pointer state.
    pub fn set_pointer(&mut self, pointer: PointerState) {
        self.pointer = pointer;
    }

    /// Releases every button of every player and resets the pointer.
    pub fn clear(&mut self) {
        self.players = [0; MAX_PLAYERS];
        self.pointer = PointerState::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_release_mask() {
        let mut s = InputState::new();
        s.press(0, Button::A);
        s.press(0, Button::Start);
        assert!(s.is_pressed(0, Button::A));
        assert!(!s.is_pressed(1, Button::A));
        assert_eq!(s.mask(0), Button::A.bit() | Button::Start.bit());
        s.release(0, Button::A);
        assert!(!s.is_pressed(0, Button::A));
        s.set(2, Button::B, true);
        assert!(s.is_pressed(2, Button::B));
        s.set_mask(3, 0x7FFF);
        assert_eq!(s.mask(3), 0x7FFF);
        s.clear();
        assert_eq!(s, InputState::new());
    }

    #[test]
    fn pointer_default_set_and_clear() {
        let mut s = InputState::new();
        assert_eq!(s.pointer(), PointerState::default());
        assert!(!s.pointer().on_screen);
        let p = PointerState {
            x: 10,
            y: 20,
            on_screen: true,
            trigger: true,
            start: true,
        };
        s.set_pointer(p);
        assert_eq!(s.pointer(), p);
        assert_ne!(s, InputState::new());
        s.clear();
        assert_eq!(s, InputState::new());
    }

    #[test]
    fn out_of_range_player() {
        let mut s = InputState::new();
        s.press(MAX_PLAYERS, Button::A);
        s.set_mask(99, 1);
        s.release(usize::MAX, Button::A);
        assert!(!s.is_pressed(MAX_PLAYERS, Button::A));
        assert_eq!(s.mask(99), 0);
    }

    #[test]
    fn bits_and_names() {
        assert_eq!(Button::Up.bit(), 1);
        assert_eq!(Button::Mode.bit(), 1 << 14);
        assert_eq!(Button::ALL.len(), 15);
        assert_eq!(Button::Select.name(), "Select");
    }
}
