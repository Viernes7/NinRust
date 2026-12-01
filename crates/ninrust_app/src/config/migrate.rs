//! Upgrades older configuration files.

use super::keys::{KeyMap, SystemKeys};
use super::model::Config;

/// Copies the legacy `[input.gameboy]` keys into `[input.gb]` and `[input.gbc]`
/// when those tables are absent from the raw file. The legacy table is kept.
pub fn migrate(config: &mut Config, raw: &toml::Table) {
    let input = raw.get("input").and_then(|v| v.as_table());
    let Some(input) = input else { return };
    if !input.contains_key("gameboy") {
        return;
    }
    let old = &config.input.gameboy;
    let legacy = KeyMap(
        [
            ("up", &old.up),
            ("down", &old.down),
            ("left", &old.left),
            ("right", &old.right),
            ("a", &old.a),
            ("b", &old.b),
            ("select", &old.select),
            ("start", &old.start),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect(),
    );
    for (name, slot) in [("gb", &mut config.input.gb), ("gbc", &mut config.input.gbc)] {
        if !input.contains_key(name) {
            *slot = SystemKeys {
                p1: legacy.clone(),
                p2: KeyMap::default(),
            };
        }
    }
}
