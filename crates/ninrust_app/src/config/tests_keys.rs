//! Tests of the per-system key tables and `[net]`.

use super::keys_default::default_keymap;
use super::*;
use ninrust_core::{Button, SystemKind};

const TILT: [(&str, Button, &str); 5] = [
    ("tilt up", Button::X, "I"),
    ("tilt down", Button::Y, "K"),
    ("tilt left", Button::L, "J"),
    ("tilt right", Button::R, "L"),
    ("tilt jump", Button::Z, "U"),
];

#[test]
fn gbc_has_tilt_buttons_and_others_do_not() {
    for (label, button, _) in TILT {
        assert!(KeySystem::Gbc.buttons().contains(&(label, button)));
        assert!(!KeySystem::Gb.buttons().iter().any(|(l, _)| *l == label));
        assert!(!KeySystem::Nes.buttons().iter().any(|(l, _)| *l == label));
    }
    assert_eq!(KeySystem::Gb.buttons().len(), 8);
    assert_eq!(KeySystem::Gbc.buttons().len(), 13);
}

#[test]
fn gbc_default_tilt_keys_are_unique() {
    let map = default_keymap(KeySystem::Gbc);
    for (label, _, key) in TILT {
        assert_eq!(map.get(label), Some(key));
    }
    let mut keys: Vec<&String> = map.0.values().collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), map.0.len());
}

#[test]
fn gbc_tilt_keys_survive_toml_and_old_files_fill_them() {
    let c = Config::default();
    let text = toml::to_string_pretty(&c).unwrap();
    assert_eq!(parse_config(&text).unwrap(), c);
    let old = parse_config("[input.gbc]\na = \"Q\"\n").unwrap();
    assert_eq!(old.keys(KeySystem::Gbc, 0).get("tilt left"), Some("J"));
}

#[test]
fn defaults_of_all_systems_cover_every_button() {
    let c = Config::default();
    for sys in KeySystem::ALL {
        let map = c.keys(sys, 0);
        for (label, _) in sys.buttons() {
            assert!(map.get(label).is_some(), "{sys:?} {label}");
        }
        assert!(c.keys(sys, 1).is_empty());
    }
    assert_eq!(c.keys(KeySystem::Gba, 0).get("l"), Some("A"));
    assert_eq!(c.keys(KeySystem::Snes, 0).get("x"), Some("D"));
    assert_eq!(c.keys(KeySystem::Genesis, 0).get("mode"), Some("Backspace"));
    assert_eq!(c.keys(KeySystem::Nes, 0).get("a"), Some("X"));
}

#[test]
fn button_translation() {
    let find = |s: KeySystem, l: &str| s.buttons().iter().find(|(n, _)| *n == l).map(|b| b.1);
    assert_eq!(find(KeySystem::Snes, "y"), Some(Button::C));
    assert_eq!(find(KeySystem::Snes, "x"), Some(Button::Z));
    assert_eq!(find(KeySystem::Genesis, "x"), Some(Button::L));
    assert_eq!(find(KeySystem::Genesis, "y"), Some(Button::R));
    assert_eq!(find(KeySystem::Genesis, "mode"), Some(Button::Select));
    assert_eq!(
        KeySystem::from_kind(SystemKind::MegaDrive),
        KeySystem::Genesis
    );
    assert_eq!(KeySystem::Gbc.label(), "Game Boy Color");
}

#[test]
fn toml_round_trip_with_player_two() {
    let mut c = Config::default();
    c.keys_mut(KeySystem::Nes, 1).set("up", "I");
    c.keys_mut(KeySystem::Snes, 0).set("a", "Q");
    c.players_overrides.insert("0000ABCD".to_string(), 4);
    c.net.input_delay = 5;
    let text = toml::to_string_pretty(&c).unwrap();
    assert!(text.contains("[input.nes.p2]"), "{text}");
    assert_eq!(parse_config(&text).unwrap(), c);
    assert_eq!(c.players_override(0xABCD), Some(4));
    assert_eq!(c.players_override(1), None);
}

#[test]
fn old_file_without_new_tables_loads() {
    let c = parse_config("[video]\nscale = 2\n").unwrap();
    assert_eq!(c.keys(KeySystem::Genesis, 0).get("c"), Some("C"));
    assert_eq!(c.net, NetConfig::default());
}

#[test]
fn partial_table_is_filled() {
    let c = parse_config("[input.nes]\na = \"Q\"\n").unwrap();
    assert_eq!(c.keys(KeySystem::Nes, 0).get("a"), Some("Q"));
    assert_eq!(c.keys(KeySystem::Nes, 0).get("b"), Some("Z"));
}

#[test]
fn input_delay_is_clamped() {
    let mut c = parse_config("[net]\ninput_delay = 9\n").unwrap();
    assert_eq!(c.sanitize().len(), 1);
    assert_eq!(c.net.input_delay, 6);
    c.net.input_delay = 0;
    c.sanitize();
    assert_eq!(c.net.input_delay, 2);
}

#[test]
fn reserved_keys_are_not_validated_here() {
    let mut c = Config::default();
    c.keys_mut(KeySystem::Nes, 0).set("a", "F11");
    assert!(c.sanitize().is_empty());
    assert_eq!(c.keys(KeySystem::Nes, 0).get("a"), Some("F11"));
}
