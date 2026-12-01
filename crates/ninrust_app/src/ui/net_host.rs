//! "Host game" window and the translation of its form into a host config.

use crate::net::{IpAddr, Ipv4Addr, SocketAddr};

use eframe::egui;
use ninrust_core::SystemKind;

use crate::net::auth;
use crate::net::{AnnounceMode, HostConfig, Timing};
use crate::texts;

/// Lowest and highest input delay the user can choose.
pub const DELAY_RANGE: std::ops::RangeInclusive<u8> = 2..=6;

/// What the user confirmed in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRequest {
    /// Name shown in the game list.
    pub party: String,
    /// Optional password.
    pub password: Option<String>,
    /// Seats of the game, host included.
    pub max_players: u8,
    /// Input delay in frames.
    pub delay: u8,
}

/// Seats a hosted game may offer: the player override of the game limited by
/// the ceiling of the core, or else the players the game supports.
pub fn max_seats(players: u8, ceiling: u8, over: Option<u8>) -> u8 {
    let ceiling = ceiling.clamp(1, 4);
    over.unwrap_or(players).clamp(1, ceiling)
}

/// Ports and game data needed to build a host config.
#[derive(Debug, Clone, Copy)]
pub struct GameInfo {
    /// System of the game.
    pub system: SystemKind,
    /// ROM checksum.
    pub rom_crc: u32,
    /// ROM length.
    pub rom_len: u32,
    /// UDP discovery port.
    pub udp_port: u16,
    /// TCP port of the game.
    pub tcp_port: u16,
}

/// Builds the session settings for a confirmed request.
pub fn host_config(req: &HostRequest, name: &str, game: GameInfo) -> HostConfig {
    HostConfig {
        bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), game.tcp_port),
        name: name.to_string(),
        party: req.party.clone(),
        password: req.password.clone(),
        system: game.system,
        rom_crc: game.rom_crc,
        rom_len: game.rom_len,
        max_players: req.max_players,
        delay: req.delay.clamp(*DELAY_RANGE.start(), *DELAY_RANGE.end()),
        announce: AnnounceMode::Lan {
            udp_port: game.udp_port,
        },
        timing: Timing::default(),
    }
}

/// State of the "Host game" window.
#[derive(Debug, Default)]
pub struct HostForm {
    open: bool,
    party: String,
    password: String,
    max_players: u8,
    delay: u8,
}

impl HostForm {
    /// Shows the window with defaults for the loaded game.
    pub fn open(&mut self, game_name: &str, seats: u8, delay: u8) {
        self.open = true;
        if self.party.is_empty() {
            self.party = game_name.to_string();
        }
        self.max_players = seats.max(2);
        self.delay = delay.clamp(*DELAY_RANGE.start(), *DELAY_RANGE.end());
    }

    /// Whether the window is visible.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the window.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Draws the window; returns the request once the user confirms.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        name: &mut String,
        seats: u8,
    ) -> Option<HostRequest> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut request = None;
        egui::Window::new("Host game")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("host_form").num_columns(2).show(ui, |ui| {
                    ui.label("Your name");
                    ui.text_edit_singleline(name);
                    ui.end_row();
                    ui.label("Game name");
                    ui.text_edit_singleline(&mut self.party);
                    ui.end_row();
                    if auth::password_supported() {
                        ui.label("Password (optional)");
                        ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
                        ui.end_row();
                    }
                    ui.label("Players");
                    if seats > 2 {
                        ui.add(egui::Slider::new(&mut self.max_players, 2..=seats));
                    } else {
                        ui.label("2");
                    }
                    ui.end_row();
                    ui.label("Input delay (frames)");
                    ui.add(egui::Slider::new(&mut self.delay, DELAY_RANGE));
                    ui.end_row();
                });
                ui.weak(texts::NET_FIREWALL);
                if ui.button("Start hosting").clicked() {
                    request = Some(self.request(seats));
                }
            });
        self.open = open && request.is_none();
        request
    }

    fn request(&self, seats: u8) -> HostRequest {
        let password = self.password.trim();
        HostRequest {
            party: self.party.trim().to_string(),
            password: (auth::password_supported() && !password.is_empty())
                .then(|| password.to_string()),
            max_players: self.max_players.clamp(2, seats.max(2)),
            delay: self.delay,
        }
    }
}
