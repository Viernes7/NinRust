//! "Configure keys" window: per-system, per-player key tables.

use eframe::egui::{self, Event, Key, RichText};
use ninrust_core::SystemKind;

use super::key_setup_grid::{assign, show_grid, supports_p2};
use super::theme;
use crate::config::keys_default::default_keymap;
use crate::config::{self, Config, KeySystem};
use crate::storage::paths::AppPaths;
use crate::texts;

/// What happened while drawing the window.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct KeySetupOutcome {
    /// A key table changed (and was saved when possible).
    pub changed: bool,
    /// The save failed with this text.
    pub error: Option<String>,
}

/// State of the key configuration window.
#[derive(Debug)]
pub struct KeySetup {
    /// Whether the window is visible.
    pub open: bool,
    capturing: Option<String>,
    sys: KeySystem,
    player: u8,
    status: Option<String>,
}

impl Default for KeySetup {
    fn default() -> Self {
        Self {
            open: false,
            capturing: None,
            sys: KeySystem::Nes,
            player: 0,
            status: None,
        }
    }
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

    /// Opens the window on the loaded system (NES without a game).
    pub fn open_for(&mut self, loaded: Option<SystemKind>) {
        self.sys = loaded.map_or(KeySystem::Nes, KeySystem::from_kind);
        self.player = 0;
        self.capturing = None;
        self.status = None;
        self.open = true;
    }

    /// Whether the next key press is being captured (game input is paused).
    pub fn capturing(&self) -> bool {
        self.open && self.capturing.is_some()
    }

    /// System whose keys are shown.
    pub fn system(&self) -> KeySystem {
        self.sys
    }

    /// Draws the window and saves every change at once.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        config: &mut Config,
        paths: &AppPaths,
    ) -> KeySetupOutcome {
        let mut out = KeySetupOutcome::default();
        if !self.open {
            self.capturing = None;
            return out;
        }
        if !supports_p2(self.sys) {
            self.player = 0;
        }
        if let Some(label) = self.capturing.clone() {
            if let Some(key) = ctx.input(|i| captured_key(&i.events)) {
                if key != Key::Escape {
                    match assign(config.keys_mut(self.sys, self.player), &label, key) {
                        Ok(()) => {
                            out.changed = true;
                            self.status = None;
                        }
                        Err(msg) => self.status = Some(msg),
                    }
                }
                self.capturing = None;
            }
        }
        let mut open = self.open;
        egui::Window::new(texts::KEY_SETUP_TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| out.changed |= self.body(ui, config));
        self.open = open;
        if out.changed {
            if let Err(e) = config::save_now(config, paths) {
                out.error = Some(texts::keys_not_saved(&e.to_string()));
            }
        }
        out
    }

    fn body(&mut self, ui: &mut egui::Ui, config: &mut Config) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(texts::KEY_SYSTEM_LABEL);
            egui::ComboBox::from_id_salt("key_system")
                .selected_text(self.sys.label())
                .show_ui(ui, |ui| {
                    for sys in KeySystem::ALL {
                        if ui
                            .selectable_value(&mut self.sys, sys, sys.label())
                            .clicked()
                        {
                            self.capturing = None;
                            self.status = None;
                        }
                    }
                });
        });
        let two = supports_p2(self.sys);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.player, 0, texts::KEY_TAB_P1);
            if two {
                ui.selectable_value(&mut self.player, 1, texts::KEY_TAB_P2);
            }
        });
        if !two {
            ui.label(RichText::new(texts::KEY_ONE_PLAYER_ONLY).color(theme::TEXT_SECONDARY));
        }
        let own = config.keys(self.sys, self.player).clone();
        let other = config.keys(self.sys, 1 - self.player).clone();
        let cleared = show_grid(
            ui,
            self.sys,
            &own,
            &other,
            &mut self.capturing,
            self.player == 1,
        );
        if let Some(label) = cleared {
            config.keys_mut(self.sys, 1).0.remove(&label);
            changed = true;
        }
        if let Some(msg) = &self.status {
            ui.label(RichText::new(msg).color(theme::ERROR));
        }
        ui.add_space(6.0);
        if ui.button(texts::KEY_DEFAULTS).clicked() {
            *config.keys_mut(self.sys, self.player) = if self.player == 0 {
                default_keymap(self.sys)
            } else {
                Default::default()
            };
            self.capturing = None;
            changed = true;
        }
        ui.label(RichText::new(texts::KEY_LEGEND_SAME).color(theme::ERROR));
        if two {
            ui.label(
                RichText::new(texts::KEY_LEGEND_CROSS).color(super::key_setup_grid::CROSS_COLOR),
            );
        }
        changed
    }
}
