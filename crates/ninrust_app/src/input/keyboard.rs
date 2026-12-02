//! Keyboard state sampling.

use eframe::egui::{self, Key};
use ninrust_core::InputState;

use super::mapping::KeyBinding;
use super::players::PlayerBindings;

/// Builds the controller state of every local player from the keys held.
///
/// The caller must skip this while a text field has keyboard focus.
pub fn keyboard_state(input: &egui::InputState, bindings: &PlayerBindings) -> InputState {
    players_from(bindings, &|key| input.key_down(key))
}

/// Pure core of [`keyboard_state`]: `is_down` answers whether a key is held.
pub fn players_from(bindings: &PlayerBindings, is_down: &dyn Fn(Key) -> bool) -> InputState {
    let mut state = InputState::new();
    for (player, list) in bindings.players.iter().enumerate() {
        press_player(&mut state, player, list, is_down);
    }
    state
}

/// Presses the buttons of `player` whose key is held.
pub fn press_player(
    state: &mut InputState,
    player: usize,
    bindings: &[KeyBinding],
    is_down: &dyn Fn(Key) -> bool,
) {
    for binding in bindings {
        if is_down(binding.key) {
            state.press(player, binding.button);
        }
    }
}

/// Player-0 state from a single binding list.
pub fn state_from(bindings: &[KeyBinding], is_down: &dyn Fn(Key) -> bool) -> InputState {
    let mut state = InputState::new();
    press_player(&mut state, 0, bindings, is_down);
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use ninrust_core::Button;

    fn bindings() -> Vec<KeyBinding> {
        vec![
            KeyBinding {
                button: Button::A,
                key: Key::X,
            },
            KeyBinding {
                button: Button::Left,
                key: Key::ArrowLeft,
            },
            KeyBinding {
                button: Button::B,
                key: Key::Z,
            },
        ]
    }

    #[test]
    fn held_keys_press_buttons() {
        let state = state_from(&bindings(), &|k| matches!(k, Key::X | Key::ArrowLeft));
        assert!(state.is_pressed(0, Button::A));
        assert!(state.is_pressed(0, Button::Left));
        assert!(!state.is_pressed(0, Button::B));
        assert!(!state.is_pressed(1, Button::A));
    }

    #[test]
    fn nothing_held_is_empty() {
        assert_eq!(state_from(&bindings(), &|_| false), InputState::new());
    }
}
