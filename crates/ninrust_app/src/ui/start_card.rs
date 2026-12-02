//! One card of the start screen: thumbnail, title, system and last played.
//!
//! Every card has the same fixed size and is laid out by hand inside a
//! rectangle chosen by the caller, so cards never depend on each other.

use std::path::PathBuf;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, StrokeKind, TextureHandle,
    UiBuilder, Vec2, text::LayoutJob, vec2,
};

use crate::recent::RecentEntry;

/// Card width in points.
pub const CARD_WIDTH: f32 = 168.0;
/// Card height in points.
pub const CARD_HEIGHT: f32 = 190.0;
/// Space between cards, horizontally and vertically.
pub const CARD_GAP: f32 = 12.0;
const PAD: f32 = 6.0;
const THUMB_HEIGHT: f32 = 112.0;
const TITLE_HEIGHT: f32 = 36.0;
const FOOTER_HEIGHT: f32 = 22.0;
const TITLE_ROWS: usize = 2;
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

/// Columns of the grid and the left margin that centres it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    /// Cards per row (at least 1).
    pub columns: usize,
    /// Space left of the first column.
    pub margin: f32,
}

/// Chooses the number of columns for `available` width and `count` cards, and
/// the margin that centres the used columns. Never more columns than cards.
pub fn grid_layout(available: f32, count: usize) -> GridLayout {
    let fit = ((available + CARD_GAP) / (CARD_WIDTH + CARD_GAP)).floor();
    let fit = if fit.is_finite() && fit >= 1.0 {
        fit as usize
    } else {
        1
    };
    let columns = fit.min(count).max(1);
    let used = columns as f32 * CARD_WIDTH + (columns - 1) as f32 * CARD_GAP;
    GridLayout {
        columns,
        margin: ((available - used) / 2.0).max(0.0),
    }
}

/// Number of rows needed for `count` cards.
pub fn grid_rows(layout: GridLayout, count: usize) -> usize {
    count.div_ceil(layout.columns)
}

/// Offset of card `index` from the top-left corner of the grid area.
pub fn card_offset(layout: GridLayout, index: usize) -> Vec2 {
    let col = (index % layout.columns) as f32;
    let row = (index / layout.columns) as f32;
    vec2(
        layout.margin + col * (CARD_WIDTH + CARD_GAP),
        row * (CARD_HEIGHT + CARD_GAP),
    )
}

/// Total height of `rows` rows of cards.
pub fn grid_height(rows: usize) -> f32 {
    if rows == 0 {
        0.0
    } else {
        rows as f32 * CARD_HEIGHT + (rows - 1) as f32 * CARD_GAP
    }
}

/// Size of an image scaled to fit inside `bounds`, keeping its aspect ratio.
pub fn fit_size(image: Vec2, bounds: Vec2) -> Vec2 {
    if image.x <= 0.0 || image.y <= 0.0 {
        return bounds;
    }
    let scale = (bounds.x / image.x).min(bounds.y / image.y);
    image * scale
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

/// Draws a card inside `rect` (use [`CARD_WIDTH`] x [`CARD_HEIGHT`]).
/// `texture` is the thumbnail, if any; `present` tells whether the ROM file
/// exists.
pub fn show_card(
    ui: &mut egui::Ui,
    rect: Rect,
    entry: &RecentEntry,
    texture: Option<&TextureHandle>,
    present: bool,
    now: u64,
) -> Option<CardAction> {
    let mut action = None;
    let sense = if present {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, ui.id().with(("card", &entry.path)), sense);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(rect));
    ui.set_clip_rect(rect.intersect(ui.clip_rect()));
    if !present {
        ui.set_opacity(0.5);
    }
    let visuals = ui.visuals();
    let (fill, stroke) = if response.hovered() {
        (
            visuals.widgets.hovered.bg_fill,
            visuals.widgets.hovered.bg_stroke,
        )
    } else {
        (
            visuals.widgets.inactive.weak_bg_fill,
            visuals.widgets.noninteractive.bg_stroke,
        )
    };
    let text_color = visuals.text_color();
    let strong_color = visuals.strong_text_color();
    ui.painter()
        .rect(rect, 6.0, fill, stroke, StrokeKind::Inside);
    if present {
        let _ = response.clone().on_hover_cursor(CursorIcon::PointingHand);
        if response.clicked() {
            action = Some(CardAction::Open(entry.path.clone()));
        }
    }

    let inner = rect.shrink(PAD);
    let thumb = Rect::from_min_size(inner.min, vec2(inner.width(), THUMB_HEIGHT));
    draw_thumb(&ui, thumb, entry, texture);

    let title_pos = Pos2::new(inner.min.x, thumb.max.y + 4.0);
    let width = inner.width();
    let mut job = LayoutJob::simple(
        entry.title.clone(),
        FontId::proportional(14.0),
        strong_color,
        width,
    );
    job.wrap.max_rows = TITLE_ROWS;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let title_clip = Rect::from_min_size(title_pos, vec2(width, TITLE_HEIGHT));
    ui.painter()
        .with_clip_rect(title_clip)
        .galley(title_pos, galley, strong_color);

    let footer = Rect::from_min_max(
        Pos2::new(inner.min.x, inner.max.y - FOOTER_HEIGHT),
        inner.max,
    );
    if present {
        let text = format!(
            "{} · {}",
            entry.system.display_name(),
            relative_date(now, entry.last_played)
        );
        ui.painter().text(
            footer.left_center(),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.0),
            text_color,
        );
    } else {
        ui.painter().text(
            footer.left_center(),
            Align2::LEFT_CENTER,
            TEXT_MISSING,
            FontId::proportional(12.0),
            Color32::LIGHT_RED,
        );
        ui.set_opacity(1.0);
        let button_rect = Rect::from_min_size(
            Pos2::new(footer.max.x - 60.0, footer.min.y),
            vec2(60.0, FOOTER_HEIGHT),
        );
        if ui
            .put(button_rect, egui::Button::new(TEXT_REMOVE).small())
            .clicked()
        {
            action = Some(CardAction::Remove(entry.path.clone()));
        }
    }
    action
}

/// Draws the thumbnail centred in `slot`, or a placeholder with the system name.
fn draw_thumb(ui: &egui::Ui, slot: Rect, entry: &RecentEntry, texture: Option<&TextureHandle>) {
    let painter = ui.painter();
    match texture {
        Some(tex) => {
            let target =
                Rect::from_center_size(slot.center(), fit_size(tex.size_vec2(), slot.size()));
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(tex.id(), target, uv, Color32::WHITE);
        }
        None => {
            painter.rect(
                slot,
                4.0,
                ui.visuals().extreme_bg_color,
                ui.visuals().widgets.noninteractive.bg_stroke,
                StrokeKind::Inside,
            );
            painter.text(
                slot.center(),
                Align2::CENTER_CENTER,
                entry.system.display_name(),
                FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
        }
    }
}
