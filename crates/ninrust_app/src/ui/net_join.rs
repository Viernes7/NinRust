//! "Join game" window: list of games found on the network, manual address
//! and the search of the ROM a party plays.

use crate::net::{IpAddr, SocketAddr};

use eframe::egui;

use crate::net::discovery::{Browser, PartyInfo};
use crate::recent::{RecentEntry, RecentList, exists};

/// A game the user chose to join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinRequest {
    /// Address of the host.
    pub target: SocketAddr,
    /// Password typed by the user, if any.
    pub password: Option<String>,
    /// ROM the party plays (`None`: the loaded game, for a manual address).
    pub rom: Option<(u32, u32)>,
}

/// First recent game with this checksum whose file still exists.
pub fn find_in_recent(recent: &RecentList, crc: u32) -> Option<&RecentEntry> {
    recent
        .entries()
        .iter()
        .find(|e| e.crc32 == crc && exists(e))
}

/// Parses "ip" or "ip:port"; a bare address uses `default_port`.
pub fn parse_target(text: &str, default_port: u16) -> Option<SocketAddr> {
    let text = text.trim();
    text.parse::<SocketAddr>().ok().or_else(|| {
        text.parse::<IpAddr>()
            .ok()
            .map(|ip| SocketAddr::new(ip, default_port))
    })
}

/// Name shown for the game of a party.
pub fn game_title(recent: &RecentList, crc: u32) -> String {
    recent
        .entries()
        .iter()
        .find(|e| e.crc32 == crc)
        .map_or_else(|| format!("Unknown game ({crc:08X})"), |e| e.title.clone())
}

/// State of the "Join game" window.
#[derive(Default)]
pub struct JoinForm {
    open: bool,
    browser: Option<Browser>,
    browser_error: Option<String>,
    ip: String,
    password: String,
}

impl JoinForm {
    /// Shows the window; the network is only touched while it is open.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Whether the window is visible.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the window and the discovery socket.
    pub fn close(&mut self) {
        self.open = false;
        self.browser = None;
        self.browser_error = None;
    }

    fn ensure_browser(&mut self, udp_port: u16) {
        if self.browser.is_some() || self.browser_error.is_some() {
            return;
        }
        match Browser::start(udp_port) {
            Ok(b) => self.browser = Some(b),
            Err(e) => self.browser_error = Some(e.to_string()),
        }
    }

    fn password(&self) -> Option<String> {
        let p = self.password.trim();
        (!p.is_empty()).then(|| p.to_string())
    }

    /// Draws the window; returns the game the user chose to join.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        name: &mut String,
        ports: (u16, u16),
        recent: &RecentList,
    ) -> Option<JoinRequest> {
        if !self.open {
            return None;
        }
        self.ensure_browser(ports.0);
        let parties = self.browser.as_ref().map(Browser::list).unwrap_or_default();
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Join game")
            .open(&mut open)
            .collapsible(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Your name");
                    ui.text_edit_singleline(name);
                    ui.label("Password");
                    ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
                });
                ui.separator();
                if let Some(e) = &self.browser_error {
                    ui.colored_label(super::theme::ERROR, e);
                } else if parties.is_empty() {
                    ui.weak("Looking for games on the local network\u{2026}");
                }
                for party in &parties {
                    if party_row(ui, party, recent) {
                        let a = &party.announce;
                        chosen = Some(JoinRequest {
                            target: party.tcp_addr(),
                            password: self.password(),
                            rom: Some((a.rom_crc, a.rom_len)),
                        });
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Address");
                    ui.text_edit_singleline(&mut self.ip);
                    let target = parse_target(&self.ip, ports.1);
                    if ui
                        .add_enabled(target.is_some(), egui::Button::new("Join"))
                        .clicked()
                        && let Some(target) = target
                    {
                        chosen = Some(JoinRequest {
                            target,
                            password: self.password(),
                            rom: None,
                        });
                    }
                });
            });
        if !open || chosen.is_some() {
            self.close();
        }
        chosen
    }
}

/// Draws one game of the list; true when its Join button was pressed.
fn party_row(ui: &mut egui::Ui, party: &PartyInfo, recent: &RecentList) -> bool {
    let a = &party.announce;
    let mut clicked = false;
    ui.horizontal(|ui| {
        let lock = if a.has_password { " (password)" } else { "" };
        ui.strong(format!("{}{lock}", a.party));
        ui.label(a.system.display_name());
        ui.label(game_title(recent, a.rom_crc));
        ui.label(format!("{}/{}", a.players, a.max_players));
        ui.add_enabled_ui(a.players < a.max_players, |ui| {
            clicked = ui.button("Join").clicked();
        });
    });
    clicked
}
