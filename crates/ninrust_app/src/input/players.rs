//! Keyboard bindings of the local players (player 1 and player 2).

use eframe::egui::Key;

use super::mapping::KeyBinding;
use crate::config::keys_default::default_keymap;
use crate::config::{Config, KeyMap, KeySystem};
use crate::texts;
use crate::ui::shortcuts;

/// Local players fed from the keyboard and gamepads.
pub const LOCAL_PLAYERS: usize = 2;

/// Resolved keyboard bindings of each local player.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerBindings {
    /// Bindings per player (index 0 = player 1).
    pub players: [Vec<KeyBinding>; LOCAL_PLAYERS],
}

/// Whether a plain key is taken by a global shortcut (pause, states, ...).
pub fn is_reserved(key: Key) -> bool {
    shortcuts::TABLE
        .iter()
        .any(|(_, s)| s.logical_key == key && s.modifiers.is_none())
}

/// Resolves a configured key name, rejecting empty, unknown and reserved keys.
pub fn resolve_key(name: &str) -> Option<Key> {
    Key::from_name(name.trim()).filter(|k| !is_reserved(*k))
}

/// Builds the bindings of both players for `sys`.
///
/// Player 1 falls back to the default key of a button with a bad name (one
/// warning each); player 2 simply leaves such a button unbound.
pub fn build_bindings(config: &Config, sys: KeySystem) -> (PlayerBindings, Vec<String>) {
    let defaults = default_keymap(sys);
    let mut out = PlayerBindings::default();
    let mut warnings = Vec::new();
    for (player, slot) in out.players.iter_mut().enumerate() {
        let map = config.keys(sys, player as u8);
        for &(label, button) in sys.buttons() {
            let name = map.get(label).unwrap_or("");
            if let Some(key) = resolve_key(name) {
                slot.push(KeyBinding { button, key });
                continue;
            }
            if player == 0 {
                let fallback = defaults.get(label).unwrap_or("");
                warnings.push(texts::unknown_key(label, name, fallback));
                if let Some(key) = Key::from_name(fallback) {
                    slot.push(KeyBinding { button, key });
                }
            } else if !name.trim().is_empty() {
                warnings.push(texts::unusable_key_p2(label, name));
            }
        }
    }
    (out, warnings)
}

/// Resolved key of `label` in `map`, if usable.
pub fn key_of(map: &KeyMap, label: &str) -> Option<Key> {
    map.get(label).and_then(resolve_key)
}
