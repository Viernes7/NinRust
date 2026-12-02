//! Start screen: centred grid of recently played games.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, ColorImage, Rect, TextureHandle, TextureOptions};

use super::session::Session;
use super::start_card::{
    CARD_HEIGHT, CARD_WIDTH, CardAction, card_offset, grid_height, grid_layout, grid_rows,
    show_card,
};
use crate::recent::{RecentEntry, exists, load_thumb};

const TEXT_TITLE: &str = "Recent games";
const TEXT_OPEN: &str = "Open ROM...";
const TEXT_EMPTY: &str = "No games yet. Open a ROM or drop a file on the window.";

/// What the start screen asks the application to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartAction {
    /// Play this ROM.
    Open(PathBuf),
    /// Forget this entry (the file is not touched).
    Remove(PathBuf),
    /// Show the file dialog.
    OpenDialog,
}

/// State of the start screen: thumbnail textures and last card rectangles.
#[derive(Default)]
pub struct StartScreen {
    textures: Vec<(u32, Option<TextureHandle>)>,
    card_rects: Vec<Rect>,
}

impl StartScreen {
    /// Creates the screen with no textures loaded.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rectangles of the cards drawn in the last frame, in entry order.
    pub fn card_rects(&self) -> &[Rect] {
        &self.card_rects
    }

    /// Frees every texture; call when a game starts.
    pub fn release(&mut self) {
        self.textures.clear();
    }

    fn texture(
        &mut self,
        ctx: &egui::Context,
        session: &Session,
        crc: u32,
    ) -> Option<&TextureHandle> {
        if !self.textures.iter().any(|(c, _)| *c == crc) {
            let tex = load_thumb(&session.paths, crc).map(|t| {
                let image =
                    ColorImage::from_rgba_unmultiplied([t.w as usize, t.h as usize], &t.rgba);
                ctx.load_texture(format!("thumb_{crc:08x}"), image, TextureOptions::NEAREST)
            });
            self.textures.push((crc, tex));
        }
        self.textures.iter().find(|(c, _)| *c == crc)?.1.as_ref()
    }

    /// Draws the cards in a centred grid of fixed-size cells.
    fn show_grid(
        &mut self,
        ui: &mut egui::Ui,
        session: &Session,
        entries: &[RecentEntry],
        now: u64,
    ) -> Option<StartAction> {
        let ctx = ui.ctx().clone();
        let mut action = None;
        self.card_rects.clear();
        let width = ui.available_width();
        let layout = grid_layout(width, entries.len());
        let height = grid_height(grid_rows(layout, entries.len()));
        let (area, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        for (index, entry) in entries.iter().enumerate() {
            let rect = Rect::from_min_size(
                area.min + card_offset(layout, index),
                egui::vec2(CARD_WIDTH, CARD_HEIGHT),
            );
            self.card_rects.push(rect);
            let present = exists(entry);
            let tex = self.texture(&ctx, session, entry.crc32).cloned();
            match show_card(ui, rect, entry, tex.as_ref(), present, now) {
                Some(CardAction::Open(p)) => action = Some(StartAction::Open(p)),
                Some(CardAction::Remove(p)) => action = Some(StartAction::Remove(p)),
                None => {}
            }
        }
        action
    }

    /// Draws the screen and returns the action the user chose, if any.
    pub fn show(&mut self, ctx: &egui::Context, session: &mut Session) -> Option<StartAction> {
        let mut action = None;
        let entries: Vec<RecentEntry> = session.recent().entries().to_vec();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading(TEXT_TITLE);
                if ui.button(TEXT_OPEN).clicked() {
                    action = Some(StartAction::OpenDialog);
                }
            });
            ui.separator();
            if entries.is_empty() {
                ui.vertical_centered(|ui| ui.label(TEXT_EMPTY));
                return;
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(a) = self.show_grid(ui, session, &entries, now) {
                        action = Some(a);
                    }
                });
        });
        if matches!(action, Some(StartAction::Open(_))) {
            self.release();
        }
        action
    }
}
