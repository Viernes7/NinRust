//! Graphical user interface (eframe/egui).

pub mod app;
pub mod dialogs;
pub mod fullscreen;
mod icon;
pub mod key_setup;
pub mod key_setup_grid;
pub mod menu_bar;
pub mod messages;
pub mod net_glue;
pub mod net_host;
pub mod net_join;
pub mod net_status;
pub mod pointer;
pub mod preflight;
pub mod region_ui;
pub mod replay_ui;
pub mod screen;
pub mod session;
pub mod shortcuts;
pub mod start;
pub mod start_card;
pub mod theme;

#[cfg(test)]
mod tests_gun_gui;
#[cfg(test)]
mod tests_icon;
#[cfg(test)]
mod tests_key_setup;
#[cfg(test)]
mod tests_net_ui;
#[cfg(test)]
mod tests_pointer;
#[cfg(test)]
mod tests_start;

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
    let mut viewport = ViewportBuilder::default()
        .with_title(texts::WINDOW_TITLE)
        .with_inner_size(size)
        .with_min_inner_size(Vec2::new(320.0, 300.0))
        .with_drag_and_drop(true)
        .with_fullscreen(preflight.config.video.fullscreen);
    if let Some(icon) = icon::window_icon() {
        viewport = viewport.with_icon(icon);
    }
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
