//! Default key names per system.

use super::keys::{KeyMap, KeySystem};

const BASE: [(&str, &str); 8] = [
    ("up", "ArrowUp"),
    ("down", "ArrowDown"),
    ("left", "ArrowLeft"),
    ("right", "ArrowRight"),
    ("a", "X"),
    ("b", "Z"),
    ("select", "Backspace"),
    ("start", "Enter"),
];

fn build(pairs: &[(&str, &str)]) -> KeyMap {
    KeyMap(
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

/// Default player 1 keys of a system.
pub fn default_keymap(sys: KeySystem) -> KeyMap {
    match sys {
        KeySystem::Nes | KeySystem::Gb => build(&BASE),
        KeySystem::Gbc => {
            let mut p: Vec<(&str, &str)> = BASE.to_vec();
            p.extend([
                ("tilt up", "I"),
                ("tilt down", "K"),
                ("tilt left", "J"),
                ("tilt right", "L"),
                ("tilt jump", "U"),
            ]);
            build(&p)
        }
        KeySystem::Gba => {
            let mut p: Vec<(&str, &str)> = BASE.to_vec();
            p.extend([("l", "A"), ("r", "S")]);
            build(&p)
        }
        KeySystem::Snes => build(&[
            ("up", "ArrowUp"),
            ("down", "ArrowDown"),
            ("left", "ArrowLeft"),
            ("right", "ArrowRight"),
            ("b", "Z"),
            ("a", "X"),
            ("y", "C"),
            ("x", "D"),
            ("l", "A"),
            ("r", "S"),
            ("select", "Backspace"),
            ("start", "Enter"),
        ]),
        KeySystem::Genesis => build(&[
            ("up", "ArrowUp"),
            ("down", "ArrowDown"),
            ("left", "ArrowLeft"),
            ("right", "ArrowRight"),
            ("a", "Z"),
            ("b", "X"),
            ("c", "C"),
            ("x", "A"),
            ("y", "S"),
            ("z", "D"),
            ("mode", "Backspace"),
            ("start", "Enter"),
        ]),
    }
}
