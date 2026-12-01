//! Tests of the key window logic.

use eframe::egui::{Event, Key, Modifiers};

use super::key_setup::captured_key;
use super::key_setup_grid::{Conflict, assign, conflicts, supports_p2};
use crate::config::keys_default::default_keymap;
use crate::config::{KeyMap, KeySystem};

fn key_event(key: Key, pressed: bool, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn captures_first_press_only() {
    let events = [
        Event::Text("a".into()),
        key_event(Key::Q, false, false),
        key_event(Key::W, true, false),
        key_event(Key::E, true, false),
    ];
    assert_eq!(captured_key(&events), Some(Key::W));
    assert_eq!(captured_key(&[key_event(Key::A, true, true)]), None);
    assert_eq!(captured_key(&[]), None);
}

#[test]
fn same_player_clash_is_red_cross_clash_is_yellow() {
    let sys = KeySystem::Nes;
    let mut p1 = default_keymap(sys);
    let mut p2 = KeyMap::default();
    assert!(
        conflicts(sys, &p1, &p2)
            .iter()
            .all(|c| *c == Conflict::None)
    );
    p1.set("b", "X");
    let marks = conflicts(sys, &p1, &p2);
    let idx = |l: &str| sys.buttons().iter().position(|(n, _)| *n == l).unwrap();
    assert_eq!(marks[idx("a")], Conflict::Same);
    assert_eq!(marks[idx("b")], Conflict::Same);
    p1.set("b", "Z");
    p2.set("a", "X");
    assert_eq!(conflicts(sys, &p1, &p2)[idx("a")], Conflict::Cross);
    assert_eq!(conflicts(sys, &p2, &p1)[idx("a")], Conflict::Cross);
}

#[test]
fn reserved_key_is_rejected() {
    let mut map = default_keymap(KeySystem::Nes);
    let err = assign(&mut map, "a", Key::F5).unwrap_err();
    assert!(err.contains("F5"), "{err}");
    assert_eq!(map.get("a"), Some("X"));
    assert!(assign(&mut map, "a", Key::Q).is_ok());
    assert_eq!(map.get("a"), Some("Q"));
}

#[test]
fn only_three_systems_have_player_two() {
    let with: Vec<_> = KeySystem::ALL
        .into_iter()
        .filter(|s| supports_p2(*s))
        .collect();
    assert_eq!(
        with,
        vec![KeySystem::Nes, KeySystem::Snes, KeySystem::Genesis]
    );
}
