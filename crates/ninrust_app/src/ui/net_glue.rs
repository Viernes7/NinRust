//! Glue between the UI, the emulation thread and the network session.
//!
//! [`SenderLink`] lets the net thread command the emulator; [`NetUi`] owns the
//! session and the windows, forwards emulator events to the session and turns
//! session events into messages and status.

use std::path::PathBuf;

use super::dialogs;
use super::menu_bar::MenuCommand;
use super::messages::Messages;
use super::net_host::{GameInfo, HostForm, HostRequest, host_config, max_seats};
use super::net_join::{JoinForm, JoinRequest, find_in_recent};
use super::net_status::{self, NetCommand, NetRules, RulesInput, Status};
use super::session::Session;
use crate::emu::{EmuCommand, EmuEvent, EmuSender};
use crate::net::{EmuLink, EndReason, JoinConfig, NetEvent, NetSession};
use crate::rom::load_rom;
use crate::texts;

/// Longest player name kept.
const MAX_NAME: usize = 20;

/// [`EmuLink`] over the command channel of the emulation thread.
pub struct SenderLink(pub EmuSender);

impl EmuLink for SenderLink {
    fn begin(&self, delay: u8) {
        self.0.send(EmuCommand::NetBegin { delay });
    }

    fn input(&self, frame: u32, player: u8, mask: u16) {
        self.0.send(EmuCommand::NetInput {
            frame,
            player,
            mask,
        });
    }

    fn end(&self) {
        self.0.send(EmuCommand::NetEnd);
    }

    fn capture_state(&self) {
        self.0.send(EmuCommand::CaptureState);
    }

    fn load_state(&self, frame: u32, state: Vec<u8>, sram: Option<Vec<u8>>) {
        self.0
            .send(EmuCommand::LoadStateBytes { frame, state, sram });
    }

    fn battery_writes(&self, on: bool) {
        self.0.send(EmuCommand::SetBatteryWrites(on));
    }
}

/// Name proposed for the local player.
fn default_name() -> String {
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER"));
    let name: String = user
        .unwrap_or_default()
        .trim()
        .chars()
        .take(MAX_NAME)
        .collect();
    if name.is_empty() {
        "Player".into()
    } else {
        name
    }
}

/// Network state of the application.
pub struct NetUi {
    session: Option<NetSession>,
    status: Status,
    host: HostForm,
    join: JoinForm,
    name: String,
    pending: Option<JoinRequest>,
}

impl NetUi {
    /// Creates the state; no socket is opened.
    pub fn new() -> Self {
        Self {
            session: None,
            status: Status::default(),
            host: HostForm::default(),
            join: JoinForm::default(),
            name: default_name(),
            pending: None,
        }
    }

    /// Whether a network session is active.
    pub fn active(&self) -> bool {
        self.session.is_some()
    }

    fn is_host(&self) -> bool {
        self.session.as_ref().is_some_and(NetSession::is_host)
    }

    /// Menu rules for the current state.
    pub fn rules(&self, session: &Session) -> NetRules {
        net_status::rules(RulesInput {
            system: session.system(),
            has_rom: session.has_rom(),
            players: seats_of(session),
            active: self.active(),
            is_host: self.is_host(),
        })
    }

    /// Whether the command must be ignored because of the active session.
    pub fn blocks(&self, command: &MenuCommand) -> bool {
        net_status::blocks(self.active(), self.is_host(), command)
    }

    /// Runs a Multiplayer menu entry.
    pub fn run(&mut self, command: NetCommand, session: &Session, messages: &mut Messages) {
        match command {
            NetCommand::Host => {
                self.join.close();
                let name = session.rom_name.clone().unwrap_or_default();
                let delay = session.config.net.input_delay;
                self.host.open(&name, seats_of(session), delay);
            }
            NetCommand::Join => {
                self.host.close();
                self.join.open();
            }
            NetCommand::Leave => self.leave(messages),
            NetCommand::Resync => {
                if let Some(net) = self.session.as_ref().filter(|n| n.is_host()) {
                    net.resync();
                    messages.info(texts::NET_RESYNC);
                }
            }
        }
    }

    /// Leaves the session (the sockets are closed).
    pub fn leave(&mut self, messages: &mut Messages) {
        if let Some(mut net) = self.session.take() {
            net.leave();
            self.status = Status::default();
            messages.info(texts::NET_LEFT);
        }
    }

    /// Closes everything before the application exits.
    pub fn shutdown(&mut self) {
        self.join.close();
        if let Some(mut net) = self.session.take() {
            net.leave();
        }
    }

    /// Forwards a lockstep event of the emulator to the session. Returns true
    /// when the event belongs to the network layer.
    ///
    /// `local_mask` is the current mask of the local player; it is sent once
    /// per emulated frame (never once per UI frame).
    pub fn on_emu_event(&mut self, event: &EmuEvent, local_mask: u16) -> bool {
        match event {
            EmuEvent::NetFrame { frame, crc } => {
                if let Some(net) = &self.session {
                    net.frame_done(*frame, *crc);
                    net.send_local(local_mask);
                }
                self.status.waiting = 0;
                self.status.silent = None;
                true
            }
            EmuEvent::NetStalled { missing, .. } => {
                self.status.waiting = *missing;
                true
            }
            EmuEvent::StateCaptured { frame, state, sram } => {
                if let Some(net) = &self.session {
                    net.state_captured(*frame, state.clone(), sram.clone());
                }
                true
            }
            _ => false,
        }
    }

    /// Per-frame work: session events, status bar and windows. Returns a ROM
    /// the application must open (to join a party).
    pub fn show(
        &mut self,
        ctx: &eframe::egui::Context,
        session: &mut Session,
        messages: &mut Messages,
    ) -> Option<PathBuf> {
        self.poll(messages);
        if let Some(request) = self.pending.take() {
            self.finish_pending(&request, session, messages);
        }
        if let Some(net) = &self.session {
            net_status::show_bar(ctx, &net.players(), &self.status, net.is_host());
        }
        let seats = seats_of(session);
        if let Some(req) = self.host.show(ctx, &mut self.name, seats) {
            self.start_host(req, session, messages);
        }
        let ports = (session.config.net.udp_port, session.config.net.tcp_port);
        let chosen = self
            .join
            .show(ctx, &mut self.name, ports, session.recent())?;
        self.begin_join(chosen, session, messages)
    }

    fn poll(&mut self, messages: &mut Messages) {
        let Some(net) = &self.session else {
            return;
        };
        let mut ended = false;
        while let Some(event) = net.poll_event() {
            match event {
                NetEvent::PlayerJoined { name, .. } => messages.info(texts::net_joined(&name)),
                NetEvent::PlayerLeft { name, .. } => messages.info(texts::net_player_left(&name)),
                NetEvent::Started { .. } => {
                    self.status.desync = false;
                    messages.info(texts::NET_STARTED);
                }
                NetEvent::Stalled { seat } => self.status.silent = Some(seat),
                NetEvent::Desync { .. } => self.status.desync = true,
                NetEvent::Ended(reason) => {
                    let text = net_status::end_text(reason);
                    if reason == EndReason::Left {
                        messages.info(text);
                    } else {
                        messages.error(text);
                    }
                    ended = true;
                }
                NetEvent::Error(text) => messages.error(text),
            }
        }
        if ended {
            self.session = None;
            self.status = Status::default();
        }
    }

    fn link(session: &Session, messages: &mut Messages) -> Option<Box<dyn EmuLink>> {
        let link = session
            .emu()
            .map(|emu| Box::new(SenderLink(emu.sender())) as Box<dyn EmuLink>);
        if link.is_none() {
            messages.error(texts::NET_NO_EMU);
        }
        link
    }

    fn start_host(&mut self, req: HostRequest, session: &mut Session, messages: &mut Messages) {
        let Some(system) = session.system() else {
            return;
        };
        session.config.net.input_delay = req.delay;
        let Some(link) = Self::link(session, messages) else {
            return;
        };
        let game = GameInfo {
            system,
            rom_crc: session.rom_crc32(),
            rom_len: session.rom_len(),
            udp_port: session.config.net.udp_port,
            tcp_port: session.config.net.tcp_port,
        };
        let mut req = req;
        if req.party.is_empty() {
            req.party = session.rom_name.clone().unwrap_or_default();
        }
        match NetSession::host(host_config(&req, &self.name, game), link) {
            Ok(net) => self.attach(net),
            Err(e) => messages.error(e.to_string()),
        }
    }

    /// Joins now when the right game is loaded; otherwise finds its file and
    /// asks the application to open it (the join then finishes).
    fn begin_join(
        &mut self,
        req: JoinRequest,
        session: &Session,
        messages: &mut Messages,
    ) -> Option<PathBuf> {
        let Some(rom) = req.rom else {
            self.start_join(&req, session, messages);
            return None;
        };
        if rom_matches(session, rom) {
            self.start_join(&req, session, messages);
            return None;
        }
        let path = match find_in_recent(session.recent(), rom.0) {
            Some(entry) => entry.path.clone(),
            None => pick_matching(session, rom, messages)?,
        };
        self.pending = Some(req);
        Some(path)
    }

    fn finish_pending(&mut self, req: &JoinRequest, session: &Session, messages: &mut Messages) {
        if req.rom.is_some_and(|rom| rom_matches(session, rom)) {
            self.start_join(req, session, messages);
        } else {
            messages.error(texts::NET_ROM_FAILED);
        }
    }

    fn start_join(&mut self, req: &JoinRequest, session: &Session, messages: &mut Messages) {
        let Some(link) = Self::link(session, messages) else {
            return;
        };
        let cfg = JoinConfig {
            target: req.target,
            password: req.password.clone(),
            rom_crc: session.rom_crc32(),
            rom_len: session.rom_len(),
            name: self.name.clone(),
        };
        match NetSession::join(cfg, link) {
            Ok(net) => self.attach(net),
            Err(e) => messages.error(e.to_string()),
        }
    }

    fn attach(&mut self, net: NetSession) {
        self.status = Status::default();
        self.session = Some(net);
    }
}

impl Default for NetUi {
    fn default() -> Self {
        Self::new()
    }
}

/// Seats the loaded game can offer (override limited by the core ceiling).
fn seats_of(session: &Session) -> u8 {
    let (players, ceiling) = session.players();
    max_seats(
        players,
        ceiling,
        session.config.players_override(session.rom_crc32()),
    )
}

/// Whether the loaded game is the one with this checksum and length.
fn rom_matches(session: &Session, (crc, len): (u32, u32)) -> bool {
    session.has_rom() && session.rom_crc32() == crc && session.rom_len() == len
}

/// Asks the user for the game file of a party and checks it (X2).
fn pick_matching(
    session: &Session,
    (crc, len): (u32, u32),
    messages: &mut Messages,
) -> Option<PathBuf> {
    let dir = PathBuf::from(&session.config.paths.last_rom_dir);
    let path = dialogs::pick_rom(Some(&dir))?;
    match load_rom(&path) {
        Ok(l) if l.rom.crc32() == crc && u32::try_from(l.rom.len()).ok() == Some(len) => Some(path),
        Ok(_) => {
            messages.error(texts::NET_ROM_MISMATCH);
            None
        }
        Err(e) => {
            messages.error(e.to_string());
            None
        }
    }
}
