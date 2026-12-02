//! Upgrades older configuration files.

use super::keys::KeyMap;
use super::model::Config;

/// Button names of the legacy `[input.gameboy]` table that map to Game Boy keys.
const LEGACY_KEYS: [&str; 8] = ["up", "down", "left", "right", "a", "b", "select", "start"];

/// Copies the legacy `[input.gameboy]` keys into `[input.gb]` and `[input.gbc]`
/// when those tables are absent from the raw file.
///
/// The legacy table is read from the raw TOML only: the typed model ignores it
/// (no `deny_unknown_fields`) and it is never written back, so after the first
/// save the file holds `[input.gb]`/`[input.gbc]` instead.
pub fn migrate(config: &mut Config, raw: &toml::Table) {
    let input = raw.get("input").and_then(|v| v.as_table());
    let Some(input) = input else { return };
    let Some(old) = input.get("gameboy").and_then(|v| v.as_table()) else {
        return;
    };
    let mut legacy = KeyMap::default();
    for name in LEGACY_KEYS {
        match old.get(name).and_then(|v| v.as_str()) {
            Some(key) if !key.trim().is_empty() => {
                legacy.0.insert(name.to_string(), key.to_string());
            }
            _ => {}
        }
    }
    for (name, slot) in [("gb", &mut config.input.gb), ("gbc", &mut config.input.gbc)] {
        if !input.contains_key(name) {
            // Keys missing from the legacy table keep their defaults.
            for (button, key) in &legacy.0 {
                slot.p1.0.insert(button.clone(), key.clone());
            }
        }
    }
}
