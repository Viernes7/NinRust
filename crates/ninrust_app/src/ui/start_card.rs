//! One card of the start screen: thumbnail, title, system and last played.

use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText, TextureHandle, Vec2};

use crate::recent::RecentEntry;

/// Card width in points.
pub const CARD_WIDTH: f32 = 168.0;
const THUMB_HEIGHT: f32 = 112.0;
const SECS_PER_DAY: u64 = 86_400;

const TEXT_MISSING: &str = "File not found";
const TEXT_REMOVE: &str = "Remove";
const TEXT_TODAY: &str = "Today";
const TEXT_YESTERDAY: &str = "Yesterday";

/// What the user did on a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardAction {
    /// Play this game.
    Open(PathBuf),
    /// Forget this game (the file is not touched).
    Remove(PathBuf),
}

/// Relative date text such as "Today", "Yesterday" or "3 days ago".
pub fn relative_date(now: u64, then: u64) -> String {
    let days = now.saturating_sub(then) / SECS_PER_DAY;
    match days {
        0 => TEXT_TODAY.to_string(),
        1 => TEXT_YESTERDAY.to_string(),
        n => format!("{n} days ago"),
    }
}

/// Draws a card. `texture` is the thumbnail, if any; `present` tells whether
/// the ROM file exists.
pub fn show_card(
    ui: &mut egui::Ui,
    entry: &RecentEntry,
    texture: Option<&TextureHandle>,
    present: bool,
    now: u64,
) -> Option<CardAction> {
    let mut action = None;
    ui.allocate_ui(Vec2::new(CARD_WIDTH, 0.0), |ui| {
        ui.set_width(CARD_WIDTH);
        ui.set_opacity(if present { 1.0 } else { 0.5 });
        ui.group(|ui| {
            ui.set_width(CARD_WIDTH - 12.0);
            let size = Vec2::new(CARD_WIDTH - 12.0, THUMB_HEIGHT);
            let clicked = match texture {
                Some(tex) => ui
                    .add_enabled(
                        present,
                        egui::Button::image(egui::Image::new(tex).fit_to_exact_size(size)),
                    )
                    .clicked(),
                None => ui
                    .add_enabled_ui(present, |ui| {
                        ui.add_sized(size, egui::Button::new(entry.system.display_name()))
                    })
                    .inner
                    .clicked(),
            };
            if clicked {
                action = Some(CardAction::Open(entry.path.clone()));
            }
            ui.add(egui::Label::new(RichText::new(&entry.title).strong()).truncate());
            ui.label(entry.system.display_name());
            ui.label(relative_date(now, entry.last_played));
            if !present {
                ui.colored_label(Color32::LIGHT_RED, TEXT_MISSING);
                ui.set_opacity(1.0);
                if ui.button(TEXT_REMOVE).clicked() {
                    action = Some(CardAction::Remove(entry.path.clone()));
                }
            }
        });
    });
    action
}
