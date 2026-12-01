//! Public API of a LAN session. A session owns one thread that does all the
//! socket work; the UI only exchanges small messages with it, so no call here
//! blocks.
//!
//! Conventions:
//! - The host sits at seat 0, guests take seats 1.. in order. The wire
//!   handshake carries no requested seat, so the password proof always uses
//!   `seat_request = 0` ([`SEAT_REQUEST`]).
//! - Inputs are delayed: the local mask given to [`NetSession::send_local`]
//!   is for frame `start + delay + n`; the frames `start..start + delay` are
//!   given to the emulator as zeros for every seat when lockstep begins.
//! - Joining or [`NetSession::resync`] makes everyone load the same state
//!   and restart lockstep at the state's frame.
//! - The v1 protocol has no roster message, so a guest only lists the host
//!   (seat 0) and itself in [`NetSession::players`].

use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use ninrust_core::SystemKind;

use super::discovery::Announcer;
use super::guest::Guest;
use super::host::Host;
use super::link::EmuLink;
use super::proto::{APP_VERSION, Announce, RejectReason};
use crate::error::{AppError, AppResult};

/// Seat requested in the password proof (see the module docs).
pub const SEAT_REQUEST: u8 = 0;

/// How the host advertises its game.
#[derive(Debug, Clone)]
pub enum AnnounceMode {
    /// Multicast and broadcast on this UDP port.
    Lan {
        /// Discovery port.
        udp_port: u16,
    },
    /// Explicit targets (tests use `127.0.0.1`).
    Targets(Vec<SocketAddr>),
    /// No announcement.
    Off,
}

/// Silence thresholds (N9).
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// A [`NetEvent::Stalled`] is raised after this much silence.
    pub warn: Duration,
    /// The peer is dropped after this much silence.
    pub drop: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            warn: Duration::from_secs(5),
            drop: Duration::from_secs(15),
        }
    }
}

/// Settings of a hosted game.
#[derive(Debug, Clone)]
pub struct HostConfig {
    /// Address to listen on (TCP, and UDP on the same port).
    pub bind: SocketAddr,
    /// Name of the local player.
    pub name: String,
    /// Name shown in the game list.
    pub party: String,
    /// Optional password.
    pub password: Option<String>,
    /// System of the game.
    pub system: SystemKind,
    /// CRC32 of the ROM.
    pub rom_crc: u32,
    /// ROM length in bytes.
    pub rom_len: u32,
    /// Seats of the game, host included (1..=4).
    pub max_players: u8,
    /// Input delay in frames.
    pub delay: u8,
    /// Announcement mode.
    pub announce: AnnounceMode,
    /// Silence thresholds.
    pub timing: Timing,
}

impl HostConfig {
    /// Starts the announcement for the current number of seated players.
    pub(crate) fn start_announcer(&self, players: u8, tcp_port: u16) -> Option<Announcer> {
        let data = Announce {
            party: self.party.clone(),
            has_password: self.password.is_some(),
            system: self.system,
            rom_crc: self.rom_crc,
            rom_len: self.rom_len,
            players,
            max_players: self.max_players,
            tcp_port,
            app_version: APP_VERSION.into(),
        };
        match &self.announce {
            AnnounceMode::Lan { udp_port } => Announcer::start(*udp_port, data).ok(),
            AnnounceMode::Targets(t) => Announcer::start_to(t.clone(), data).ok(),
            AnnounceMode::Off => None,
        }
    }
}

/// Settings to join a game.
#[derive(Debug, Clone)]
pub struct JoinConfig {
    /// TCP address of the host (UDP uses the same port).
    pub target: SocketAddr,
    /// Password, if the game has one.
    pub password: Option<String>,
    /// CRC32 of the local ROM.
    pub rom_crc: u32,
    /// Local ROM length in bytes.
    pub rom_len: u32,
    /// Name of the local player.
    pub name: String,
}

/// A participant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    /// Seat number (0 is the host).
    pub seat: u8,
    /// Player name.
    pub name: String,
    /// Whether this is the local player.
    pub local: bool,
}

/// Why a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// The local user left.
    Left,
    /// The host left or closed the game.
    HostLeft,
    /// The host stopped answering.
    TimedOut,
    /// The host refused us.
    Rejected(RejectReason),
    /// The host could not be reached.
    ConnectFailed,
    /// The host sent invalid data.
    ProtocolError,
}

/// Something the UI should know about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetEvent {
    /// A player took a seat.
    PlayerJoined {
        /// Seat taken.
        seat: u8,
        /// Player name.
        name: String,
    },
    /// A player left; the seat now sends zero input.
    PlayerLeft {
        /// Seat freed.
        seat: u8,
        /// Player name.
        name: String,
    },
    /// Lockstep (re)started from the shared state.
    Started {
        /// Frame of the state.
        frame: u32,
    },
    /// A peer has been silent for a while.
    Stalled {
        /// Seat of the silent peer.
        seat: u8,
    },
    /// Checksums differ at this frame.
    Desync {
        /// Frame number.
        frame: u32,
    },
    /// The session is over.
    Ended(EndReason),
    /// Human-readable problem.
    Error(String),
}

pub(crate) enum Cmd {
    Local(u16),
    Frame(u32, u32),
    State(u32, Vec<u8>, Option<Vec<u8>>),
    Resync,
    Leave,
}

/// Plumbing shared by the host and guest loops.
pub(crate) struct Shared {
    pub emu: Box<dyn EmuLink>,
    pub rx: Receiver<Cmd>,
    pub ev: Sender<NetEvent>,
    pub players: Arc<Mutex<Vec<PlayerInfo>>>,
}

impl Shared {
    pub fn emit(&self, e: NetEvent) {
        let _ = self.ev.send(e);
    }

    pub fn publish(&self, list: Vec<PlayerInfo>) {
        *lock(&self.players) = list;
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Handle of a running session (host or guest).
pub struct NetSession {
    cmd: Sender<Cmd>,
    events: Receiver<NetEvent>,
    players: Arc<Mutex<Vec<PlayerInfo>>>,
    thread: Option<JoinHandle<()>>,
    local: Option<SocketAddr>,
    host: bool,
}

impl NetSession {
    fn plumbing(emu: Box<dyn EmuLink>) -> (Shared, Sender<Cmd>, Receiver<NetEvent>) {
        let (cmd, rx) = mpsc::channel();
        let (ev, events) = mpsc::channel();
        let players = Arc::new(Mutex::new(Vec::new()));
        (
            Shared {
                emu,
                rx,
                ev,
                players,
            },
            cmd,
            events,
        )
    }

    fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> AppResult<JoinHandle<()>> {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(f)
            .map_err(|e| AppError::Usage(format!("Cannot start network thread: {e}")))
    }

    /// Opens a game: listens, announces it and waits for players.
    pub fn host(cfg: HostConfig, emu: Box<dyn EmuLink>) -> AppResult<NetSession> {
        let (shared, cmd, events) = Self::plumbing(emu);
        let players = Arc::clone(&shared.players);
        let host = Host::bind(cfg, shared)?;
        let local = Some(host.local_addr());
        let thread = Self::spawn("net-host", move || host.run())?;
        Ok(Self {
            cmd,
            events,
            players,
            thread: Some(thread),
            local,
            host: true,
        })
    }

    /// Joins a game. Never blocks: connection problems and refusals arrive as
    /// [`NetEvent::Ended`].
    pub fn join(cfg: JoinConfig, emu: Box<dyn EmuLink>) -> AppResult<NetSession> {
        Self::join_with_timing(cfg, emu, Timing::default())
    }

    /// Like [`NetSession::join`] with custom silence thresholds.
    pub fn join_with_timing(
        cfg: JoinConfig,
        emu: Box<dyn EmuLink>,
        timing: Timing,
    ) -> AppResult<NetSession> {
        let (shared, cmd, events) = Self::plumbing(emu);
        let players = Arc::clone(&shared.players);
        let guest = Guest::new(cfg, shared, timing);
        let thread = Self::spawn("net-guest", move || guest.run())?;
        Ok(Self {
            cmd,
            events,
            players,
            thread: Some(thread),
            local: None,
            host: false,
        })
    }

    /// Address the host listens on (hosts only).
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.local
    }

    /// Whether this session is the host.
    pub fn is_host(&self) -> bool {
        self.host
    }

    /// Local player's mask; call once per emulated frame.
    pub fn send_local(&self, mask: u16) {
        let _ = self.cmd.send(Cmd::Local(mask));
    }

    /// Forwards `EmuEvent::NetFrame`.
    pub fn frame_done(&self, frame: u32, crc: u32) {
        let _ = self.cmd.send(Cmd::Frame(frame, crc));
    }

    /// Forwards `EmuEvent::StateCaptured`.
    pub fn state_captured(&self, frame: u32, state: Vec<u8>, sram: Option<Vec<u8>>) {
        let _ = self.cmd.send(Cmd::State(frame, state, sram));
    }

    /// Next pending event, if any.
    pub fn poll_event(&self) -> Option<NetEvent> {
        self.events.try_recv().ok()
    }

    /// Current participants.
    pub fn players(&self) -> Vec<PlayerInfo> {
        lock(&self.players).clone()
    }

    /// Host only: sends the current state to everyone again.
    pub fn resync(&self) {
        let _ = self.cmd.send(Cmd::Resync);
    }

    /// Leaves the session and stops its thread.
    pub fn leave(&mut self) {
        let _ = self.cmd.send(Cmd::Leave);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for NetSession {
    fn drop(&mut self) {
        self.leave();
    }
}
