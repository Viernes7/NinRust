//! Keyboard binding type shared by the input modules.

use eframe::egui::Key;
use ninrust_core::Button;

/// One keyboard key bound to one emulated button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBinding {
    /// Emulated button.
    pub button: Button,
    /// Keyboard key that presses it.
    pub key: Key,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_round_trip() {
        for &key in Key::ALL {
            assert_eq!(Key::from_name(key.name()), Some(key), "{key:?}");
        }
    }
}
