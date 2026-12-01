//! The eframe application: wires input, session, menu and screen together.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, ViewportCommand};
use ninrust_core::InputState;

use super::key_setup::KeySetup;
use super::menu_bar::{self, MenuCommand, MenuState};
use super::messages::Messages;
use super::net_glue::NetUi;
use super::pointer;
use super::region_ui;
use super::replay_ui::{self, ReplayFlags};
use super::screen::Screen;
use super::session::{Preflight, Session};
use super::shortcuts::{self, UiAction};
use super::start::{StartAction, StartScreen};
use super::{dialogs, fullscreen, theme};
use crate::config::KeySystem;
use crate::config::RegionChoice;
use crate::emu::{EmuCommand, EmuEvent};
use crate::input::gamepad::Gamepads;
use crate::input::keyboard::keyboard_state;
use crate::input::opposing::OpposingFilter;
use crate::input::players::{PlayerBindings, build_bindings};
use crate::texts;

/// Main application state; owns everything the UI needs.
pub struct NinRustApp {
    session: Session,
    screen: Screen,
    start: StartScreen,
    messages: Messages,
    bindings: PlayerBindings,
    gamepads: Gamepads,
    last_input: InputState,
    opposing: OpposingFilter,
    key_setup: KeySetup,
    show_about: bool,
    paused: bool,
    focus_paused: bool,
    focused: bool,
    replay: ReplayFlags,
    mega_drive: bool,
    net: NetUi,
}

impl NinRustApp {
    /// Builds the application from the data loaded before the window.
    pub fn new(cc: &eframe::CreationContext<'_>, pre: Preflight, rom: Option<PathBuf>) -> Self {
        theme::apply(&cc.egui_ctx);
        let mut messages = pre.messages;
        let session = Session::new(pre.paths, pre.config, &mut messages);
        let (bindings, warnings) = build_bindings(&session.config, KeySystem::Nes);
        for w in warnings {
            messages.warn(w);
        }
        let mut gamepads = Gamepads::new();
        if let Some(w) = gamepads.take_warning() {
            messages.warn(w);
        }
        let mut app = Self {
            session,
            screen: Screen::new(),
            start: StartScreen::new(),
            messages,
            bindings,
            gamepads,
            last_input: InputState::new(),
            opposing: OpposingFilter::new(),
            key_setup: KeySetup::new(),
            show_about: false,
            paused: false,
            focus_paused: false,
            focused: true,
            replay: ReplayFlags::default(),
            mega_drive: false,
            net: NetUi::new(),
        };
        if let Some(path) = rom {
            app.open_rom(&cc.egui_ctx, &path);
        }
        app
    }

    fn open_rom(&mut self, ctx: &egui::Context, path: &Path) {
        if self.session.open_rom(path, &mut self.messages) {
            self.start.release();
            self.screen.invalidate();
            self.mega_drive = is_mega_drive(path);
            self.rebuild_bindings();
            self.paused = false;
            self.replay = ReplayFlags::default();
            self.focus_paused = false;
            self.last_input = InputState::new();
            self.opposing.reset();
            let name = self.session.rom_name.clone().unwrap_or_default();
            self.messages.info(texts::rom_loaded(&name));
            let title = region_ui::window_title(&name, self.session.region());
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
    }

    /// Resolves the keyboard bindings of both players for the loaded system.
    fn rebuild_bindings(&mut self) {
        let sys = self
            .session
            .system()
            .map_or(KeySystem::Nes, KeySystem::from_kind);
        let (bindings, warnings) = build_bindings(&self.session.config, sys);
        self.bindings = bindings;
        for w in warnings {
            self.messages.warn(w);
        }
    }

    /// Stores the region setting of the loaded game and restarts it so the new
    /// timing applies (the state slot is kept).
    fn set_region(&mut self, ctx: &egui::Context, choice: RegionChoice) {
        if !self.session.set_region_choice(choice) {
            return;
        }
        let Some(path) = self.session.rom_path().map(Path::to_path_buf) else {
            return;
        };
        let slot = self.session.slot();
        self.open_rom(ctx, &path);
        self.session.select_slot(slot);
        if let Some(info) = self.session.region() {
            self.messages.info(region_ui::changed_message(info));
        }
    }

    fn pick_and_open(&mut self, ctx: &egui::Context) {
        let dir = PathBuf::from(&self.session.config.paths.last_rom_dir);
        if let Some(path) = dialogs::pick_rom(Some(&dir)) {
            self.open_rom(ctx, &path);
        }
    }

    fn command_for(&self, action: UiAction) -> MenuCommand {
        let cfg = &self.session.config;
        match action {
            UiAction::OpenRom => MenuCommand::OpenRom,
            UiAction::TogglePause => MenuCommand::TogglePause,
            UiAction::Reset => MenuCommand::Reset,
            UiAction::ToggleFullscreen => MenuCommand::SetFullscreen(!cfg.video.fullscreen),
            UiAction::ToggleMute => MenuCommand::SetMuted(!cfg.audio.muted),
            UiAction::ExitFullscreen => MenuCommand::SetFullscreen(false),
            UiAction::SaveState => MenuCommand::SaveState,
            UiAction::LoadState => MenuCommand::LoadState,
            UiAction::PrevSlot => MenuCommand::PrevSlot,
            UiAction::NextSlot => MenuCommand::NextSlot,
            UiAction::ToggleRecording => MenuCommand::ToggleRecording,
        }
    }

    fn run_command(&mut self, ctx: &egui::Context, command: MenuCommand) {
        if self.net.blocks(&command) {
            return;
        }
        match command {
            MenuCommand::OpenRom => self.pick_and_open(ctx),
            MenuCommand::Exit => ctx.send_viewport_cmd(ViewportCommand::Close),
            MenuCommand::TogglePause => {
                self.paused = !self.paused;
                self.session.send(if self.paused {
                    EmuCommand::Pause
                } else {
                    EmuCommand::Resume
                });
            }
            MenuCommand::Reset => self.session.send(EmuCommand::Reset),
            MenuCommand::SetRegion(choice) => self.set_region(ctx, choice),
            MenuCommand::SaveState => self.session.save_state(),
            MenuCommand::LoadState => self.session.load_state(),
            MenuCommand::SelectSlot(slot) => {
                self.session.select_slot(slot);
                self.announce_slot();
            }
            MenuCommand::PrevSlot => {
                self.session.prev_slot();
                self.announce_slot();
            }
            MenuCommand::NextSlot => {
                self.session.next_slot();
                self.announce_slot();
            }
            MenuCommand::ToggleRecording => replay_ui::toggle_recording(&self.session, self.replay),
            MenuCommand::PlayReplay => replay_ui::play_replay(&self.session),
            MenuCommand::SetScale(scale) => {
                self.session.config.video.scale = scale;
                let size = self.screen.frame_size() * f32::from(scale);
                let size = egui::vec2(size.x, size.y + menu_bar::MENU_BAR_HEIGHT);
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            }
            MenuCommand::SetSmooth(on) => self.session.config.video.smooth = on,
            MenuCommand::SetFullscreen(on) => {
                fullscreen::set(ctx, &mut self.session.config, on);
            }
            MenuCommand::SetMuted(on) => {
                self.session.config.audio.muted = on;
                self.session.control.set_muted(on);
            }
            MenuCommand::SetVolume(v) => {
                self.session.config.audio.volume = v.clamp(0.0, 1.0);
                self.session.control.set_volume(v);
            }
            MenuCommand::ConfigureKeys => self.key_setup.open_for(self.session.system()),
            MenuCommand::CloseGame => {
                self.session.close_game();
                self.screen.invalidate();
                self.mega_drive = false;
                ctx.send_viewport_cmd(ViewportCommand::Title(texts::WINDOW_TITLE.into()));
            }
            MenuCommand::Net(cmd) => self.net.run(cmd, &self.session, &mut self.messages),
            MenuCommand::About => self.show_about = true,
        }
    }

    fn announce_slot(&mut self) {
        let slot = self.session.slot();
        self.messages.info(texts::state_slot_selected(slot));
    }

    fn collect_input(&mut self, ctx: &egui::Context) {
        if self.key_setup.capturing() {
            return;
        }
        let mut state = if ctx.wants_keyboard_input() {
            InputState::new()
        } else {
            ctx.input(|i| keyboard_state(i, &self.bindings))
        };
        let pad = self.gamepads.poll();
        for player in 0..crate::input::players::LOCAL_PLAYERS {
            state.set_mask(player, state.mask(player) | pad.mask(player));
        }
        let frame = self.screen.frame_size();
        state.set_pointer(pointer::pointer_state(
            self.mega_drive,
            pointer::sample(ctx),
            self.screen.image_rect(),
            self.screen.area_rect(),
            frame,
        ));
        let state = self.opposing.apply(state);
        if state != self.last_input {
            self.last_input = state;
            self.session.send(EmuCommand::SetInput(state));
        }
    }

    fn handle_focus(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        if focused == self.focused {
            return;
        }
        self.focused = focused;
        if !focused {
            if !self.paused && !self.net.active() {
                self.session.send(EmuCommand::Pause);
                self.focus_paused = true;
            }
        } else if self.focus_paused {
            self.focus_paused = false;
            if !self.paused {
                self.session.send(EmuCommand::Resume);
            }
        }
    }

    fn drain_events(&mut self) {
        let Some(emu) = self.session.emu() else {
            return;
        };
        let mut events = Vec::new();
        while let Some(event) = emu.try_event() {
            events.push(event);
        }
        for event in events {
            match event {
                EmuEvent::Error(text) => self.messages.error(text),
                EmuEvent::Notice(text) => self.messages.warn(text),
                EmuEvent::StateSaved(s) => self.messages.info(texts::state_saved(s)),
                EmuEvent::StateLoaded(s) => self.messages.info(texts::state_loaded(s)),
                other if self.net.on_emu_event(&other, self.last_input.mask(0)) => {}
                other => {
                    if self.replay.apply(&other) {
                        replay_ui::announce(&other, &mut self.messages);
                    }
                }
            }
        }
    }

    fn draw(&mut self, ctx: &egui::Context) {
        let fullscreen = self.session.config.video.fullscreen;
        if !fullscreen {
            let menu = MenuState {
                config: &self.session.config,
                paused: self.paused,
                slot: self.session.slot(),
                has_rom: self.session.has_rom(),
                replay: self.replay,
                region: self.session.region(),
                net: self.net.rules(&self.session),
            };
            for cmd in menu_bar::show_state(ctx, &menu) {
                self.run_command(ctx, cmd);
            }
        }
        self.messages.show(ctx);
        if let Some(rom) = self.net.show(ctx, &mut self.session, &mut self.messages) {
            self.open_rom(ctx, &rom);
        }
        let smooth = self.session.config.video.smooth;
        if let Some(emu) = self.session.emu() {
            self.screen.update(ctx, emu, smooth);
        }
        if self.session.has_rom() {
            let frame = egui::Frame::NONE.fill(Color32::BLACK);
            egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                self.screen.show(ui, self.mega_drive);
            });
        } else {
            self.show_start(ctx);
        }
        let outcome = self
            .key_setup
            .show(ctx, &mut self.session.config, &self.session.paths);
        if let Some(e) = outcome.error {
            self.messages.error(e);
        }
        if outcome.changed {
            self.rebuild_bindings();
        }
        if self.show_about {
            self.show_about = menu_bar::about_window(ctx);
        }
    }
}

impl NinRustApp {
    /// Shows the recent-games screen (no game loaded) and runs its action.
    fn show_start(&mut self, ctx: &egui::Context) {
        match self.start.show(ctx, &mut self.session) {
            Some(StartAction::Open(path)) => self.open_rom(ctx, &path),
            Some(StartAction::Remove(path)) => {
                self.session.remove_recent(&path, &mut self.messages);
            }
            Some(StartAction::OpenDialog) => self.pick_and_open(ctx),
            None => {}
        }
    }
}

/// Whether the ROM at `path` is a Mega Drive game (the mouse then acts as a light gun).
fn is_mega_drive(path: &Path) -> bool {
    crate::rom::load_rom(path)
        .is_ok_and(|loaded| loaded.rom.kind() == ninrust_core::SystemKind::MegaDrive)
}

impl eframe::App for NinRustApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let fullscreen = self.session.config.video.fullscreen;
        let blocked = self.key_setup.capturing();
        for action in shortcuts::poll(ctx, fullscreen, blocked) {
            let command = self.command_for(action);
            self.run_command(ctx, command);
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        let dropped = dropped.filter(|_| !self.net.active());
        if let Some(path) = dropped {
            self.open_rom(ctx, &path);
        }
        self.collect_input(ctx);
        self.handle_focus(ctx);
        self.drain_events();
        self.draw(ctx);
        ctx.request_repaint();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.net.shutdown();
        self.session.shutdown();
    }
}
