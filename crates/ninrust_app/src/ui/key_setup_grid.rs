//! Button grid of the key window: conflict colors and key assignment.

use eframe::egui::{self, Color32, Key, RichText};

use super::theme;
use crate::config::{KeyMap, KeySystem};
use crate::input::players::{is_reserved, key_of};
use crate::texts;

/// Yellow of a key shared with the other player.
pub const CROSS_COLOR: Color32 = Color32::from_rgb(0xE6, 0xC2, 0x3A);

/// How a key clashes with the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// No clash.
    None,
    /// Same key on the other player (yellow).
    Cross,
    /// Same key twice in the same player (red).
    Same,
}

/// Systems with a second local player.
pub fn supports_p2(sys: KeySystem) -> bool {
    matches!(sys, KeySystem::Nes | KeySystem::Snes | KeySystem::Genesis)
}

/// Conflict of every button of `sys` (display order) for the player owning `own`.
pub fn conflicts(sys: KeySystem, own: &KeyMap, other: &KeyMap) -> Vec<Conflict> {
    let own_keys: Vec<Option<Key>> = sys.buttons().iter().map(|(l, _)| key_of(own, l)).collect();
    let other_keys: Vec<Option<Key>> = sys
        .buttons()
        .iter()
        .map(|(l, _)| key_of(other, l))
        .collect();
    own_keys
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let Some(key) = key else {
                return Conflict::None;
            };
            let twice = own_keys
                .iter()
                .enumerate()
                .any(|(j, k)| j != i && k.as_ref() == Some(key));
            if twice {
                Conflict::Same
            } else if other_keys.contains(&Some(*key)) {
                Conflict::Cross
            } else {
                Conflict::None
            }
        })
        .collect()
}

/// Binds `key` to `label`, refusing keys used by global shortcuts.
pub fn assign(map: &mut KeyMap, label: &str, key: Key) -> Result<(), String> {
    if is_reserved(key) {
        return Err(texts::key_reserved(key.name()));
    }
    map.set(label, key.name());
    Ok(())
}

/// Draws the rows of one player. Clicking a key starts capturing it
/// (`capturing` = label); returns the label whose "Clear" was clicked.
pub fn show_grid(
    ui: &mut egui::Ui,
    sys: KeySystem,
    own: &KeyMap,
    other: &KeyMap,
    capturing: &mut Option<String>,
    allow_clear: bool,
) -> Option<String> {
    let marks = conflicts(sys, own, other);
    let mut cleared = None;
    egui::Grid::new(("key_rows", sys.label(), allow_clear))
        .num_columns(3)
        .show(ui, |ui| {
            for (i, (label, _)) in sys.buttons().iter().enumerate() {
                ui.label(label.to_uppercase());
                let active = capturing.as_deref() == Some(*label);
                let text = if active {
                    texts::KEY_CAPTURE_HINT.to_string()
                } else {
                    own.get(label).unwrap_or("").to_string()
                };
                let mut rich = RichText::new(text);
                match marks.get(i) {
                    Some(Conflict::Same) => rich = rich.color(theme::ERROR),
                    Some(Conflict::Cross) => rich = rich.color(CROSS_COLOR),
                    _ => {}
                }
                if ui.selectable_label(active, rich).clicked() {
                    *capturing = Some((*label).to_string());
                }
                if allow_clear && ui.small_button(texts::KEY_CLEAR).clicked() {
                    cleared = Some((*label).to_string());
                }
                ui.end_row();
            }
        });
    cleared
}
