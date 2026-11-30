//! Pure mapping between configured key names and emulated buttons.

use eframe::egui::Key;
use ninrust_core::Button;

use crate::config::GameBoyKeys;
use crate::texts;

/// One keyboard key bound to one emulated button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBinding {
    /// Emulated button.
    pub button: Button,
    /// Keyboard key that presses it.
    pub key: Key,
}

/// The Game Boy buttons in display order.
pub const GAMEBOY_BUTTONS: [Button; 12] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
    Button::L,
    Button::R,
    Button::C,
    Button::Z,
];

/// Returns the configured key name of a Game Boy button.
pub fn key_name(keys: &GameBoyKeys, button: Button) -> Option<&str> {
    match button {
        Button::Up => Some(&keys.up),
        Button::Down => Some(&keys.down),
        Button::Left => Some(&keys.left),
        Button::Right => Some(&keys.right),
        Button::A => Some(&keys.a),
        Button::B => Some(&keys.b),
        Button::Select => Some(&keys.select),
        Button::Start => Some(&keys.start),
        Button::L => Some(&keys.l),
        Button::R => Some(&keys.r),
        Button::C => Some(&keys.c),
        Button::Z => Some(&keys.z),
        _ => None,
    }
}

/// Stores a key name for a Game Boy button; other buttons are ignored.
pub fn set_key_name(keys: &mut GameBoyKeys, button: Button, name: &str) {
    let slot = match button {
        Button::Up => &mut keys.up,
        Button::Down => &mut keys.down,
        Button::Left => &mut keys.left,
        Button::Right => &mut keys.right,
        Button::A => &mut keys.a,
        Button::B => &mut keys.b,
        Button::Select => &mut keys.select,
        Button::Start => &mut keys.start,
        Button::L => &mut keys.l,
        Button::R => &mut keys.r,
        Button::C => &mut keys.c,
        Button::Z => &mut keys.z,
        _ => return,
    };
    *slot = name.to_string();
}

/// Default Game Boy key names.
pub fn default_gameboy_keys() -> GameBoyKeys {
    GameBoyKeys::default()
}

/// Buttons whose key is also used by another button.
pub fn duplicate_buttons(keys: &GameBoyKeys) -> Vec<Button> {
    let resolved = |b: Button| key_name(keys, b).and_then(|n| Key::from_name(n.trim()));
    GAMEBOY_BUTTONS
        .into_iter()
        .filter(|&b| {
            let own = resolved(b);
            own.is_some()
                && GAMEBOY_BUTTONS
                    .into_iter()
                    .any(|other| other != b && resolved(other) == own)
        })
        .collect()
}

/// Resolves key names to bindings. Unknown names fall back to the default key
/// of that button and produce one warning each.
pub fn gameboy_bindings(keys: &GameBoyKeys) -> (Vec<KeyBinding>, Vec<String>) {
    let defaults = default_gameboy_keys();
    let mut bindings = Vec::new();
    let mut warnings = Vec::new();
    for button in GAMEBOY_BUTTONS {
        let name = key_name(keys, button).unwrap_or("");
        if let Some(key) = Key::from_name(name.trim()) {
            bindings.push(KeyBinding { button, key });
            continue;
        }
        let fallback = key_name(&defaults, button).unwrap_or("");
        warnings.push(texts::unknown_key(button.name(), name, fallback));
        if let Some(key) = Key::from_name(fallback) {
            bindings.push(KeyBinding { button, key });
        }
    }
    (bindings, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse_without_warnings() {
        let (bindings, warnings) = gameboy_bindings(&default_gameboy_keys());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(bindings.len(), 12);
        let key_of = |b: Button| bindings.iter().find(|x| x.button == b).map(|x| x.key);
        assert_eq!(key_of(Button::C), Some(Key::C));
        assert_eq!(key_of(Button::Z), Some(Key::D));
        let a = bindings.iter().find(|b| b.button == Button::A);
        assert_eq!(a.map(|b| b.key), Some(Key::X));
        let start = bindings.iter().find(|b| b.button == Button::Start);
        assert_eq!(start.map(|b| b.key), Some(Key::Enter));
    }

    #[test]
    fn unknown_name_falls_back_with_warning() {
        let mut keys = default_gameboy_keys();
        keys.a = "NotAKey".to_string();
        let (bindings, warnings) = gameboy_bindings(&keys);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("NotAKey"));
        let a = bindings.iter().find(|b| b.button == Button::A);
        assert_eq!(a.map(|b| b.key), Some(Key::X));
    }

    #[test]
    fn set_key_name_updates_field() {
        let mut keys = default_gameboy_keys();
        set_key_name(&mut keys, Button::B, "Q");
        assert_eq!(key_name(&keys, Button::B), Some("Q"));
        set_key_name(&mut keys, Button::C, "W");
        assert_eq!(key_name(&keys, Button::C), Some("W"));
        set_key_name(&mut keys, Button::X, "W");
        assert_eq!(key_name(&keys, Button::X), None);
    }

    #[test]
    fn duplicates_are_reported() {
        let mut keys = default_gameboy_keys();
        assert!(duplicate_buttons(&keys).is_empty());
        keys.b = keys.a.clone();
        let dup = duplicate_buttons(&keys);
        assert_eq!(dup, vec![Button::A, Button::B]);
    }

    #[test]
    fn shoulder_buttons_are_bound_and_checked() {
        let (bindings, _) = gameboy_bindings(&default_gameboy_keys());
        let key_of = |b: Button| bindings.iter().find(|x| x.button == b).map(|x| x.key);
        assert_eq!(key_of(Button::L), Some(Key::A));
        assert_eq!(key_of(Button::R), Some(Key::S));
        let mut keys = default_gameboy_keys();
        keys.r = keys.l.clone();
        assert_eq!(duplicate_buttons(&keys), vec![Button::L, Button::R]);
        set_key_name(&mut keys, Button::R, "D");
        assert_eq!(key_name(&keys, Button::R), Some("D"));
    }

    #[test]
    fn key_names_round_trip() {
        for &key in Key::ALL {
            assert_eq!(Key::from_name(key.name()), Some(key), "{key:?}");
        }
    }
}
