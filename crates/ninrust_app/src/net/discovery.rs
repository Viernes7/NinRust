//! LAN discovery: the host announces its game once a second over UDP
//! (multicast plus broadcast) and browsers list what they hear.

use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::proto::{Announce, Message};
use crate::error::{AppError, AppResult};

/// Multicast group used for announcements.
pub const MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 71, 60);
/// Time between two announcements.
pub const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(1);
/// A party disappears from the list after this long without announcements.
pub const PARTY_TTL: Duration = Duration::from_secs(3);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn net_err(what: &str, e: std::io::Error) -> AppError {
    AppError::Usage(format!("{what}: {e}"))
}

/// A game found on the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyInfo {
    /// Address of the host (source of the announcement).
    pub ip: IpAddr,
    /// What the host announced.
    pub announce: Announce,
}

impl PartyInfo {
    /// Address to connect to over TCP.
    pub fn tcp_addr(&self) -> SocketAddr {
        SocketAddr::new(self.ip, self.announce.tcp_port)
    }
}

/// Host side: repeats an [`Announce`] until dropped.
pub struct Announcer {
    data: Arc<Mutex<Announce>>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Announcer {
    /// Announces to the multicast group and the broadcast address on `udp_port`.
    pub fn start(udp_port: u16, announce: Announce) -> AppResult<Self> {
        let targets = vec![
            SocketAddr::new(IpAddr::V4(MULTICAST_GROUP), udp_port),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), udp_port),
        ];
        Self::start_to(targets, announce)
    }

    /// Announces to explicit targets (used by tests with `127.0.0.1`).
    pub fn start_to(targets: Vec<SocketAddr>, announce: Announce) -> AppResult<Self> {
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|e| net_err("Cannot open announcement socket", e))?;
        // Best effort: these only matter for the real multicast/broadcast targets.
        let _ = sock.set_broadcast(true);
        let _ = sock.set_multicast_ttl_v4(1);
        let _ = sock.set_multicast_loop_v4(true);
        let data = Arc::new(Mutex::new(announce));
        let (stop, rx) = mpsc::channel::<()>();
        let shared = Arc::clone(&data);
        let thread = std::thread::Builder::new()
            .name("net-announcer".into())
            .spawn(move || {
                loop {
                    let bytes = Message::Announce(lock(&shared).clone()).encode();
                    for t in &targets {
                        let _ = sock.send_to(&bytes, t);
                    }
                    // Wakes immediately when the sender is dropped or signalled.
                    match rx.recv_timeout(ANNOUNCE_INTERVAL) {
                        Err(RecvTimeoutError::Timeout) => {}
                        _ => break,
                    }
                }
            })
            .map_err(|e| net_err("Cannot start announcer", e))?;
        Ok(Self {
            data,
            stop: Some(stop),
            thread: Some(thread),
        })
    }

    /// Updates the announced data (for example the player count).
    pub fn update(&self, f: impl FnOnce(&mut Announce)) {
        f(&mut lock(&self.data));
    }
}

impl Drop for Announcer {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Seen {
    party: PartyInfo,
    at: Instant,
}

/// Client side: listens for announcements until dropped.
pub struct Browser {
    seen: Arc<Mutex<Vec<Seen>>>,
    ttl: Duration,
    local: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Browser {
    /// Listens on `udp_port` of every interface and joins the multicast group.
    pub fn start(udp_port: u16) -> AppResult<Self> {
        Self::start_on(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), udp_port),
            PARTY_TTL,
        )
    }

    /// Listens on an explicit address. Multicast is joined only when the
    /// address is unspecified (tests bind `127.0.0.1:0`).
    pub fn start_on(bind: SocketAddr, ttl: Duration) -> AppResult<Self> {
        let sock = UdpSocket::bind(bind).map_err(|e| net_err("Cannot listen for games", e))?;
        if bind.ip().is_unspecified() {
            // Without multicast, broadcast announcements still arrive.
            let _ = sock.join_multicast_v4(&MULTICAST_GROUP, &Ipv4Addr::UNSPECIFIED);
        }
        sock.set_read_timeout(Some(Duration::from_millis(200)))
            .map_err(|e| net_err("Cannot configure socket", e))?;
        let local = sock
            .local_addr()
            .map_err(|e| net_err("Cannot read address", e))?;
        let seen = Arc::new(Mutex::new(Vec::<Seen>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (s2, st2) = (Arc::clone(&seen), Arc::clone(&stop));
        let thread = std::thread::Builder::new()
            .name("net-browser".into())
            .spawn(move || {
                let mut buf = [0u8; 2048];
                while !st2.load(Ordering::Relaxed) {
                    match sock.recv_from(&mut buf) {
                        Ok((n, from)) => {
                            if let Ok(Message::Announce(a)) = Message::decode(&buf[..n]) {
                                record(&s2, from.ip(), a);
                            }
                        }
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        // Windows reports ICMP errors of earlier sends as resets.
                        Err(e) if e.kind() == ErrorKind::ConnectionReset => {}
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| net_err("Cannot start browser", e))?;
        Ok(Self {
            seen,
            ttl,
            local,
            stop,
            thread: Some(thread),
        })
    }

    /// Address the browser listens on.
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Games heard within the time-to-live, oldest announcement first.
    pub fn list(&self) -> Vec<PartyInfo> {
        let mut seen = lock(&self.seen);
        let ttl = self.ttl;
        seen.retain(|s| s.at.elapsed() <= ttl);
        seen.iter().map(|s| s.party.clone()).collect()
    }
}

fn record(seen: &Mutex<Vec<Seen>>, ip: IpAddr, announce: Announce) {
    let mut seen = lock(seen);
    let party = PartyInfo { ip, announce };
    let key = (party.ip, party.announce.tcp_port);
    let entry = Seen {
        party,
        at: Instant::now(),
    };
    match seen
        .iter_mut()
        .find(|s| (s.party.ip, s.party.announce.tcp_port) == key)
    {
        Some(slot) => *slot = entry,
        None => seen.push(entry),
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
