//! Top menu bar. Draws widgets and returns the commands the user chose.

use eframe::egui::{self, KeyboardShortcut};

use super::net_status::{NetCommand, NetRules};
use super::region_ui;
use super::replay_ui::ReplayFlags;
use super::shortcuts;
use super::theme;
use crate::config::{Config, RegionChoice};
use crate::rom::region::RegionInfo;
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
    /// Emulation > Region (NES) > Auto / NTSC / PAL.
    SetRegion(RegionChoice),
    /// State > Save state.
    SaveState,
    /// State > Load state.
    LoadState,
    /// State > Slot > n.
    SelectSlot(u8),
    /// State > Previous slot.
    PrevSlot,
    /// State > Next slot.
    NextSlot,
    /// Replay > Start / Stop recording.
    ToggleRecording,
    /// Replay > Play replay.
    PlayReplay,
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
    /// File > Close game.
    CloseGame,
    /// Multiplayer menu entry.
    Net(NetCommand),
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

/// What the menu needs to know to draw itself.
pub struct MenuState<'a> {
    /// Live configuration.
    pub config: &'a Config,
    /// The game is paused.
    pub paused: bool,
    /// Active state slot.
    pub slot: u8,
    /// A game is loaded.
    pub has_rom: bool,
    /// Recording / playback flags.
    pub replay: ReplayFlags,
    /// Region of the loaded NES game.
    pub region: Option<RegionInfo>,
    /// What network play allows.
    pub net: NetRules,
}

/// Draws the menu bar of a game that is not played over the network.
pub fn show(
    ctx: &egui::Context,
    config: &Config,
    paused: bool,
    slot: u8,
    has_rom: bool,
    replay: ReplayFlags,
    region: Option<RegionInfo>,
) -> Vec<MenuCommand> {
    let net = NetRules {
        reset: true,
        save_state: true,
        close_game: has_rom,
        ..NetRules::default()
    };
    let menu = MenuState {
        config,
        paused,
        slot,
        has_rom,
        replay,
        region,
        net,
    };
    show_state(ctx, &menu)
}

/// Draws the menu bar panel and returns the chosen commands.
pub fn show_state(ctx: &egui::Context, menu: &MenuState) -> Vec<MenuCommand> {
    let MenuState {
        config,
        paused,
        slot,
        has_rom,
        replay,
        region,
        net,
    } = *menu;
    let mut out = Vec::new();
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                ui.add_enabled_ui(!net.locked, |ui| {
                    if item(ui, "Open ROM\u{2026}", Some(&shortcuts::OPEN_ROM)) {
                        out.push(MenuCommand::OpenRom);
                    }
                });
                ui.add_enabled_ui(net.close_game, |ui| {
                    if item(ui, "Close game", None) {
                        out.push(MenuCommand::CloseGame);
                    }
                });
                ui.separator();
                if item(ui, "Exit", None) {
                    out.push(MenuCommand::Exit);
                }
            });
            ui.menu_button("Emulation", |ui| {
                let label = if paused { "Resume" } else { "Pause" };
                ui.add_enabled_ui(!net.locked, |ui| {
                    if item(ui, label, Some(&shortcuts::PAUSE)) {
                        out.push(MenuCommand::TogglePause);
                    }
                });
                ui.add_enabled_ui(net.reset, |ui| {
                    if item(ui, "Reset", Some(&shortcuts::RESET)) {
                        out.push(MenuCommand::Reset);
                    }
                });
                ui.separator();
                ui.add_enabled_ui(!net.locked, |ui| {
                    region_ui::region_menu(ui, region, &mut out);
                });
            });
            ui.menu_button("State", |ui| state_menu(ui, slot, has_rom, net, &mut out));
            ui.menu_button("Replay", |ui| {
                replay_menu(ui, has_rom && !net.locked, replay, &mut out);
            });
            ui.menu_button("Multiplayer", |ui| net_menu(ui, net, &mut out));
            ui.menu_button("Options", |ui| options_menu(ui, config, &mut out));
            ui.menu_button("Help", |ui| {
                if item(ui, "About NinRust", None) {
                    out.push(MenuCommand::About);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                region_ui::status_label(ui, region);
                ui.add_space(8.0);
                if replay.recording {
                    ui.colored_label(theme::ERROR, "\u{25cf} REC");
                } else if replay.playing {
                    ui.colored_label(theme::SUCCESS, "\u{25b6} REPLAY");
                }
            });
        });
    });
    out
}

fn replay_menu(ui: &mut egui::Ui, has_rom: bool, replay: ReplayFlags, out: &mut Vec<MenuCommand>) {
    ui.add_enabled_ui(has_rom, |ui| {
        let label = if replay.recording {
            "Stop recording"
        } else {
            "Start recording"
        };
        if item(ui, label, Some(&shortcuts::RECORD)) {
            out.push(MenuCommand::ToggleRecording);
        }
        if item(ui, "Play replay\u{2026}", None) {
            out.push(MenuCommand::PlayReplay);
        }
    });
}

fn net_menu(ui: &mut egui::Ui, net: NetRules, out: &mut Vec<MenuCommand>) {
    let entries = [
        ("Host game\u{2026}", net.host, NetCommand::Host),
        ("Join game\u{2026}", net.join, NetCommand::Join),
        ("Leave game", net.leave, NetCommand::Leave),
        ("Resync", net.resync, NetCommand::Resync),
    ];
    for (label, enabled, command) in entries {
        ui.add_enabled_ui(enabled, |ui| {
            if item(ui, label, None) {
                out.push(MenuCommand::Net(command));
            }
        });
    }
    if let Some(reason) = net.reason {
        ui.separator();
        ui.weak(reason);
    }
}

fn state_menu(
    ui: &mut egui::Ui,
    slot: u8,
    has_rom: bool,
    net: NetRules,
    out: &mut Vec<MenuCommand>,
) {
    ui.add_enabled_ui(has_rom, |ui| {
        ui.add_enabled_ui(net.save_state, |ui| {
            if item(ui, "Save state", Some(&shortcuts::SAVE_STATE)) {
                out.push(MenuCommand::SaveState);
            }
        });
        ui.add_enabled_ui(!net.locked, |ui| {
            if item(ui, "Load state", Some(&shortcuts::LOAD_STATE)) {
                out.push(MenuCommand::LoadState);
            }
        });
        ui.menu_button("Slot", |ui| {
            let mut chosen = slot;
            for n in 0..=9u8 {
                ui.radio_value(&mut chosen, n, n.to_string());
            }
            if chosen != slot {
                out.push(MenuCommand::SelectSlot(chosen));
                ui.close();
            }
        });
        if item(ui, "Previous slot", Some(&shortcuts::PREV_SLOT)) {
            out.push(MenuCommand::PrevSlot);
        }
        if item(ui, "Next slot", Some(&shortcuts::NEXT_SLOT)) {
            out.push(MenuCommand::NextSlot);
        }
    });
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
