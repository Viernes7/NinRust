//! Keyboard state sampling.

use eframe::egui::{self, Key};
use ninrust_core::InputState;

use super::mapping::KeyBinding;

/// Builds the player-0 controller state from the keys currently held.
///
/// The caller must skip this while a text field has keyboard focus.
pub fn keyboard_state(input: &egui::InputState, bindings: &[KeyBinding]) -> InputState {
    state_from(bindings, &|key| input.key_down(key))
}

/// Pure core of [`keyboard_state`]: `is_down` answers whether a key is held.
pub fn state_from(bindings: &[KeyBinding], is_down: &dyn Fn(Key) -> bool) -> InputState {
    let mut state = InputState::new();
    for binding in bindings {
        if is_down(binding.key) {
            state.press(0, binding.button);
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::mapping::{default_gameboy_keys, gameboy_bindings};
    use ninrust_core::Button;

    #[test]
    fn held_keys_press_buttons() {
        let (bindings, _) = gameboy_bindings(&default_gameboy_keys());
        let state = state_from(&bindings, &|k| matches!(k, Key::X | Key::ArrowLeft));
        assert!(state.is_pressed(0, Button::A));
        assert!(state.is_pressed(0, Button::Left));
        assert!(!state.is_pressed(0, Button::B));
        assert!(!state.is_pressed(1, Button::A));
    }

    #[test]
    fn nothing_held_is_empty() {
        let (bindings, _) = gameboy_bindings(&default_gameboy_keys());
        assert_eq!(state_from(&bindings, &|_| false), InputState::new());
    }
}
