//! "Configure keys" window for the Game Boy.

use eframe::egui::{self, Event, Key, RichText};
use ninrust_core::Button;

use super::theme;
use crate::config::GameBoyKeys;
use crate::input::mapping::{
    GAMEBOY_BUTTONS, default_gameboy_keys, duplicate_buttons, key_name, set_key_name,
};
use crate::texts;

/// State of the key configuration window.
#[derive(Debug, Default)]
pub struct KeySetup {
    /// Whether the window is visible.
    pub open: bool,
    capturing: Option<Button>,
}

/// First key press in `events`, if any.
pub fn captured_key(events: &[Event]) -> Option<Key> {
    events.iter().find_map(|e| match e {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            ..
        } => Some(*key),
        _ => None,
    })
}

impl KeySetup {
    /// Creates a closed window state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the next key press is being captured (game input is paused).
    pub fn capturing(&self) -> bool {
        self.open && self.capturing.is_some()
    }

    /// Draws the window; returns true when `keys` changed.
    pub fn show(&mut self, ctx: &egui::Context, keys: &mut GameBoyKeys) -> bool {
        if !self.open {
            self.capturing = None;
            return false;
        }
        let mut changed = false;
        if let Some(button) = self.capturing {
            if let Some(key) = ctx.input(|i| captured_key(&i.events)) {
                if key != Key::Escape {
                    set_key_name(keys, button, key.name());
                    changed = true;
                }
                self.capturing = None;
            }
        }
        let duplicates = duplicate_buttons(keys);
        let mut open = self.open;
        egui::Window::new(texts::KEY_SETUP_TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("key_rows").num_columns(2).show(ui, |ui| {
                    for button in GAMEBOY_BUTTONS {
                        ui.label(button.name());
                        let capturing = self.capturing == Some(button);
                        let text = if capturing {
                            texts::KEY_CAPTURE_HINT.to_string()
                        } else {
                            key_name(keys, button).unwrap_or("").to_string()
                        };
                        let mut rich = RichText::new(text);
                        if duplicates.contains(&button) {
                            rich = rich.color(theme::ERROR);
                        }
                        if ui.selectable_label(capturing, rich).clicked() {
                            self.capturing = Some(button);
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                if ui.button("Restore defaults").clicked() {
                    *keys = default_gameboy_keys();
                    self.capturing = None;
                    changed = true;
                }
            });
        self.open = open;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;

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
}
