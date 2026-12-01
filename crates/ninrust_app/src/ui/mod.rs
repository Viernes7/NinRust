//! Graphical user interface (eframe/egui).

pub mod app;
pub mod dialogs;
pub mod fullscreen;
pub mod key_setup;
pub mod menu_bar;
pub mod messages;
pub mod pointer;
pub mod region_ui;
pub mod replay_ui;
pub mod screen;
pub mod session;
pub mod shortcuts;
pub mod theme;

#[cfg(test)]
mod tests_gun_gui;
#[cfg(test)]
mod tests_pointer;

use std::path::PathBuf;

use eframe::egui::{Vec2, ViewportBuilder};

use crate::error::{AppError, AppResult};
use crate::texts;

/// Opens the main window and runs the application until it is closed.
pub fn run_gui(rom: Option<PathBuf>) -> AppResult<()> {
    let preflight = session::prepare();
    let scale = f32::from(preflight.config.video.scale);
    let base = screen::DEFAULT_FRAME_SIZE;
    let size = Vec2::new(base.x * scale, base.y * scale + menu_bar::MENU_BAR_HEIGHT);
    let viewport = ViewportBuilder::default()
        .with_title(texts::WINDOW_TITLE)
        .with_inner_size(size)
        .with_min_inner_size(Vec2::new(320.0, 300.0))
        .with_drag_and_drop(true)
        .with_fullscreen(preflight.config.video.fullscreen);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        texts::WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(app::NinRustApp::new(cc, preflight, rom)))),
    )
    .map_err(|e| AppError::Video(e.to_string()))
}
