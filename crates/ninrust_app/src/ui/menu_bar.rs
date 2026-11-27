//! Top menu bar. Draws widgets and returns the commands the user chose.

use eframe::egui::{self, KeyboardShortcut};

use super::shortcuts;
use crate::config::Config;
use crate::texts;

/// Height reserved for the menu bar when sizing the window.
pub const MENU_BAR_HEIGHT: f32 = 26.0;

/// Something the user asked for through the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuCommand {
    /// File > Open ROM.
    OpenRom,
    /// File > Exit.
    Exit,
    /// Emulation > Pause / Resume.
    TogglePause,
    /// Emulation > Reset.
    Reset,
    /// Options > Scale.
    SetScale(u8),
    /// Options > Smooth filtering.
    SetSmooth(bool),
    /// Options > Fullscreen (also used by the shortcuts).
    SetFullscreen(bool),
    /// Options > Mute.
    SetMuted(bool),
    /// Options > volume slider (0.0 to 1.0).
    SetVolume(f32),
    /// Options > Configure keys.
    ConfigureKeys,
    /// Help > About.
    About,
}

fn item(ui: &mut egui::Ui, label: &str, shortcut: Option<&KeyboardShortcut>) -> bool {
    let mut button = egui::Button::new(label);
    if let Some(s) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(s));
    }
    let clicked = ui.add(button).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// Draws the menu bar panel and returns the chosen commands.
pub fn show(ctx: &egui::Context, config: &Config, paused: bool) -> Vec<MenuCommand> {
    let mut out = Vec::new();
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if item(ui, "Open ROM\u{2026}", Some(&shortcuts::OPEN_ROM)) {
                    out.push(MenuCommand::OpenRom);
                }
                ui.separator();
                if item(ui, "Exit", None) {
                    out.push(MenuCommand::Exit);
                }
            });
            ui.menu_button("Emulation", |ui| {
                let label = if paused { "Resume" } else { "Pause" };
                if item(ui, label, Some(&shortcuts::PAUSE)) {
                    out.push(MenuCommand::TogglePause);
                }
                if item(ui, "Reset", Some(&shortcuts::RESET)) {
                    out.push(MenuCommand::Reset);
                }
            });
            ui.menu_button("Options", |ui| options_menu(ui, config, &mut out));
            ui.menu_button("Help", |ui| {
                if item(ui, "About NinRust", None) {
                    out.push(MenuCommand::About);
                }
            });
        });
    });
    out
}

fn options_menu(ui: &mut egui::Ui, config: &Config, out: &mut Vec<MenuCommand>) {
    ui.menu_button("Scale", |ui| {
        let mut scale = config.video.scale;
        for s in 1..=8u8 {
            ui.radio_value(&mut scale, s, format!("{s}\u{d7}"));
        }
        if scale != config.video.scale {
            out.push(MenuCommand::SetScale(scale));
            ui.close();
        }
    });
    let mut smooth = config.video.smooth;
    if ui.checkbox(&mut smooth, "Smooth filtering").changed() {
        out.push(MenuCommand::SetSmooth(smooth));
    }
    let mut fullscreen = config.video.fullscreen;
    let text = ui.ctx().format_shortcut(&shortcuts::FULLSCREEN);
    if ui
        .checkbox(&mut fullscreen, format!("Fullscreen  ({text})"))
        .changed()
    {
        out.push(MenuCommand::SetFullscreen(fullscreen));
    }
    let mut muted = config.audio.muted;
    let text = ui.ctx().format_shortcut(&shortcuts::MUTE);
    if ui.checkbox(&mut muted, format!("Mute  ({text})")).changed() {
        out.push(MenuCommand::SetMuted(muted));
    }
    let mut percent = config.audio.volume * 100.0;
    let slider = egui::Slider::new(&mut percent, 0.0..=100.0)
        .suffix(" %")
        .text("Volume");
    if ui.add(slider).changed() {
        out.push(MenuCommand::SetVolume(percent / 100.0));
    }
    ui.separator();
    if item(ui, "Configure keys\u{2026}", None) {
        out.push(MenuCommand::ConfigureKeys);
    }
}

/// Draws the About window; returns false once closed.
pub fn about_window(ctx: &egui::Context) -> bool {
    let mut open = true;
    egui::Window::new("About NinRust")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading(texts::APP_NAME);
            ui.label(format!("Version {}", texts::APP_VERSION));
            ui.label(texts::ABOUT_TEXT);
        });
    open
}
