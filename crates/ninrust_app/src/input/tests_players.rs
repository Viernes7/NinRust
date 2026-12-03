//! Tests of per-player bindings and sampling.

use eframe::egui::Key;
use ninrust_core::Button;

use super::keyboard::players_from;
use super::players::{build_bindings, is_reserved};
use crate::config::{Config, KeySystem};

fn two_player_config() -> Config {
    let mut c = Config::default();
    for (label, key) in [("up", "I"), ("down", "K"), ("a", "J"), ("start", "U")] {
        c.keys_mut(KeySystem::Nes, 1).set(label, key);
    }
    c
}

#[test]
fn snes_y_maps_to_core_c() {
    let (b, warnings) = build_bindings(&Config::default(), KeySystem::Snes);
    assert!(warnings.is_empty(), "{warnings:?}");
    let y = b.players[0].iter().find(|x| x.key == Key::C);
    assert_eq!(y.map(|x| x.button), Some(Button::C));
    let x = b.players[0].iter().find(|x| x.key == Key::D);
    assert_eq!(x.map(|x| x.button), Some(Button::Z));
}

#[test]
fn empty_player_two_presses_nothing() {
    let (b, _) = build_bindings(&Config::default(), KeySystem::Nes);
    assert!(b.players[1].is_empty());
    let all = players_from(&b, &|_| true);
    assert_eq!(all.mask(1), 0);
    assert_ne!(all.mask(0), 0);
}

#[test]
fn both_players_are_sampled_separately() {
    let (b, w) = build_bindings(&two_player_config(), KeySystem::Nes);
    assert!(w.is_empty(), "{w:?}");
    let s = players_from(&b, &|k| matches!(k, Key::X | Key::J | Key::I));
    assert!(s.is_pressed(0, Button::A));
    assert!(!s.is_pressed(1, Button::B));
    assert!(s.is_pressed(1, Button::A));
    assert!(s.is_pressed(1, Button::Up));
    assert!(!s.is_pressed(0, Button::Up));
}

#[test]
fn bad_names_fall_back_for_p1_and_unbind_for_p2() {
    let mut c = two_player_config();
    c.keys_mut(KeySystem::Nes, 0).set("a", "Nope");
    c.keys_mut(KeySystem::Nes, 1).set("b", "F5");
    let (b, w) = build_bindings(&c, KeySystem::Nes);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(
        b.players[0]
            .iter()
            .any(|x| x.button == Button::A && x.key == Key::X)
    );
    assert!(!b.players[1].iter().any(|x| x.button == Button::B));
}

#[test]
fn shortcut_keys_are_reserved() {
    assert!(is_reserved(Key::P));
    assert!(is_reserved(Key::F11));
    assert!(!is_reserved(Key::O));
}

#[test]
fn gbc_j_tilts_left_for_player_one() {
    let (b, warnings) = build_bindings(&Config::default(), KeySystem::Gbc);
    assert!(warnings.is_empty(), "{warnings:?}");
    let state = players_from(&b, &|k| k == Key::J);
    assert!(state.is_pressed(0, Button::L));
    assert!(!state.is_pressed(0, Button::R));
}

#[test]
fn gbc_u_pops_kirby_as_z_for_player_one() {
    let (b, warnings) = build_bindings(&Config::default(), KeySystem::Gbc);
    assert!(warnings.is_empty(), "{warnings:?}");
    let state = players_from(&b, &|k| k == Key::U);
    assert!(state.is_pressed(0, Button::Z));
    assert!(!state.is_pressed(0, Button::X));
}
