//! Network play status: menu rules, rules during a game, the player bar and
//! the texts of how a session ended.

use eframe::egui;
use ninrust_core::SystemKind;

use super::menu_bar::MenuCommand;
use super::theme;
use crate::net::proto::RejectReason;
use crate::net::{EndReason, PlayerInfo};
use crate::texts;

/// Entries of the Multiplayer menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetCommand {
    /// Multiplayer > Host game.
    Host,
    /// Multiplayer > Join game.
    Join,
    /// Multiplayer > Leave game.
    Leave,
    /// Multiplayer > Resync (host only).
    Resync,
}

/// What the menus may do in the current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetRules {
    /// "Host game" is enabled.
    pub host: bool,
    /// "Join game" is enabled.
    pub join: bool,
    /// "Leave game" is enabled.
    pub leave: bool,
    /// "Resync" is enabled.
    pub resync: bool,
    /// A session is active: pause, load state, replays, region and opening
    /// another game are disabled (N10).
    pub locked: bool,
    /// Reset is enabled (host only during a session).
    pub reset: bool,
    /// Save state is enabled (host only during a session).
    pub save_state: bool,
    /// "Close game" is enabled.
    pub close_game: bool,
    /// Why the host and join entries are disabled, if they are.
    pub reason: Option<&'static str>,
}

/// State the rules depend on.
#[derive(Debug, Clone, Copy)]
pub struct RulesInput {
    /// System of the loaded game.
    pub system: Option<SystemKind>,
    /// A game is loaded.
    pub has_rom: bool,
    /// Players the loaded game supports.
    pub players: u8,
    /// A network session is active.
    pub active: bool,
    /// The active session is hosted here.
    pub is_host: bool,
}

/// Whether the system can be played over the network (X3).
pub fn supports_net(kind: SystemKind) -> bool {
    matches!(
        kind,
        SystemKind::Nes | SystemKind::Snes | SystemKind::MegaDrive
    )
}

/// Computes which menu entries are enabled.
pub fn rules(i: RulesInput) -> NetRules {
    if i.active {
        return NetRules {
            leave: true,
            resync: i.is_host,
            locked: true,
            reset: i.is_host,
            save_state: i.is_host,
            ..NetRules::default()
        };
    }
    let reason = match i.system {
        _ if !i.has_rom => Some(texts::NET_NEED_GAME),
        Some(kind) if !supports_net(kind) => Some(texts::NET_UNSUPPORTED),
        _ if i.players < 2 => Some(texts::NET_ONE_PLAYER),
        _ => None,
    };
    NetRules {
        host: reason.is_none(),
        join: reason.is_none(),
        reset: true,
        save_state: true,
        close_game: i.has_rom,
        reason,
        ..NetRules::default()
    }
}

/// Whether a menu command must be ignored while a session is active.
pub fn blocks(active: bool, is_host: bool, command: &MenuCommand) -> bool {
    if !active {
        return false;
    }
    match command {
        MenuCommand::OpenRom
        | MenuCommand::TogglePause
        | MenuCommand::LoadState
        | MenuCommand::ToggleRecording
        | MenuCommand::PlayReplay
        | MenuCommand::SetRegion(_)
        | MenuCommand::CloseGame => true,
        MenuCommand::Reset | MenuCommand::SaveState => !is_host,
        _ => false,
    }
}

/// Warnings shown in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Status {
    /// Bit per player whose input is missing.
    pub waiting: u8,
    /// A peer has been silent for a while (seat).
    pub silent: Option<u8>,
    /// The checksums of the players differ.
    pub desync: bool,
}

impl Status {
    /// The warning line, if there is anything to warn about.
    pub fn warning(&self) -> Option<String> {
        let mut missing: Vec<u8> = (0..4u8).filter(|p| self.waiting & (1 << p) != 0).collect();
        if let Some(seat) = self.silent
            && !missing.contains(&seat)
        {
            missing.push(seat);
        }
        if !missing.is_empty() {
            let numbers: Vec<u8> = missing.iter().map(|p| p + 1).collect();
            return Some(texts::net_waiting(&numbers));
        }
        self.desync.then(|| texts::NET_DESYNC.to_string())
    }
}

/// Text of the reason a session ended.
pub fn end_text(reason: EndReason) -> String {
    match reason {
        EndReason::Left => texts::NET_LEFT.into(),
        EndReason::HostLeft => "The host closed the game.".into(),
        EndReason::TimedOut => "The connection to the host timed out.".into(),
        EndReason::ConnectFailed => "Could not connect to the host.".into(),
        EndReason::ProtocolError => "The host sent invalid data.".into(),
        EndReason::Rejected(r) => reject_text(r).into(),
    }
}

fn reject_text(reason: RejectReason) -> &'static str {
    match reason {
        RejectReason::Protocol => "The host uses a different network protocol version.",
        RejectReason::AppVersion => "The host runs a different NinRust version.",
        RejectReason::RomMismatch => "The host is playing a different game.",
        RejectReason::Password => "Wrong or missing password.",
        RejectReason::Full => "The game is full.",
        RejectReason::Busy => "The host cannot accept players right now.",
    }
}

/// Label of a seated player: "P1 Name (you)".
pub fn player_label(p: &PlayerInfo) -> String {
    let you = if p.local { " (you)" } else { "" };
    format!("P{} {}{you}", u16::from(p.seat) + 1, p.name)
}

/// Draws the bar with the seated players and the warnings.
pub fn show_bar(ctx: &egui::Context, players: &[PlayerInfo], status: &Status, host: bool) {
    egui::TopBottomPanel::bottom("net_status").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(if host { "Hosting:" } else { "Joined:" });
            for p in players {
                ui.label(player_label(p));
            }
            if let Some(text) = status.warning() {
                ui.colored_label(theme::ERROR, text);
            }
        });
    });
}
