//! Connections of a host: a non-blocking framed TCP connection, the
//! handshake that admits players (D3, X2, N7, N9) and the table of seated
//! peers.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use super::auth;
use super::proto::{Challenge, Hello, Message, ProtoError, RejectReason, check_app_version};
use super::session::{SEAT_REQUEST, Timing};

/// Non-blocking TCP connection that frames [`Message`]s.
pub struct Conn {
    stream: TcpStream,
    rbuf: Vec<u8>,
    wbuf: VecDeque<u8>,
    /// Set once the peer closed or the socket failed.
    pub closed: bool,
}

impl Conn {
    /// Wraps a connected stream.
    pub fn new(stream: TcpStream) -> std::io::Result<Self> {
        stream.set_nonblocking(true)?;
        let _ = stream.set_nodelay(true);
        Ok(Self {
            stream,
            rbuf: Vec::new(),
            wbuf: VecDeque::new(),
            closed: false,
        })
    }

    /// Queues a message and tries to write it.
    pub fn send(&mut self, m: &Message) {
        self.wbuf.extend(m.encode());
        self.flush();
    }

    /// Writes as much queued data as the socket accepts.
    pub fn flush(&mut self) {
        while !self.wbuf.is_empty() && !self.closed {
            let (head, _) = self.wbuf.as_slices();
            match self.stream.write(head) {
                Ok(0) => self.closed = true,
                Ok(n) => drop(self.wbuf.drain(..n)),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.closed = true,
            }
        }
    }

    /// Reads and decodes every complete message that arrived.
    pub fn poll(&mut self) -> Result<Vec<Message>, ProtoError> {
        let mut tmp = [0u8; 16 * 1024];
        while !self.closed {
            match self.stream.read(&mut tmp) {
                Ok(0) => self.closed = true,
                Ok(n) => self.rbuf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => self.closed = true,
            }
        }
        let mut out = Vec::new();
        while let Some(total) = Message::peek_len(&self.rbuf)? {
            if self.rbuf.len() < total {
                break;
            }
            let msg = Message::decode(&self.rbuf[..total]);
            self.rbuf.drain(..total);
            out.push(msg?);
        }
        Ok(out)
    }
}

/// Longest time a connection may take to finish the handshake.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// A connection that has not been given a seat yet.
pub struct Pending {
    /// The connection.
    pub conn: Conn,
    /// Address of the remote end.
    pub ip: IpAddr,
    since: Instant,
    hello: Option<Hello>,
    challenge: Option<Challenge>,
}

impl Pending {
    /// Starts the handshake of a freshly accepted connection.
    pub fn new(conn: Conn, ip: IpAddr) -> Self {
        Self {
            conn,
            ip,
            since: Instant::now(),
            hello: None,
            challenge: None,
        }
    }
}

/// What the host requires from a joining player.
pub struct Rules<'a> {
    /// CRC32 of the hosted ROM.
    pub rom_crc: u32,
    /// Length of the hosted ROM.
    pub rom_len: u32,
    /// Password, if any.
    pub password: Option<&'a str>,
    /// Whether a seat is free.
    pub seat_free: bool,
}

/// Outcome of one handshake step.
pub enum Step {
    /// Still waiting for the peer.
    Keep(Pending),
    /// The peer passed every check.
    Admit(Pending, Hello),
    /// The peer was refused or went away.
    Drop,
}

fn refuse(mut p: Pending, reason: RejectReason) -> Step {
    p.conn.send(&Message::Reject { reason });
    Step::Drop
}

fn check_hello(rules: &Rules, h: &Hello) -> Result<(), RejectReason> {
    check_app_version(&h.app_version)?;
    if h.rom_crc != rules.rom_crc || h.rom_len != rules.rom_len {
        return Err(RejectReason::RomMismatch);
    }
    if rules.seat_free {
        Ok(())
    } else {
        Err(RejectReason::Full)
    }
}

/// Advances the handshake of `p` with whatever the peer sent (D3, X2, N7).
pub fn handshake(mut p: Pending, rules: &Rules) -> Step {
    p.conn.flush();
    let msgs = match p.conn.poll() {
        Ok(m) => m,
        Err(ProtoError::Version(_)) => return refuse(p, RejectReason::Protocol),
        Err(_) => return Step::Drop,
    };
    for m in msgs {
        match (m, p.hello.is_some()) {
            (Message::Hello(h), false) => {
                if let Err(r) = check_hello(rules, &h) {
                    return refuse(p, r);
                }
                if rules.password.is_none() {
                    return Step::Admit(p, h);
                }
                let Ok(c) = auth::new_challenge() else {
                    return refuse(p, RejectReason::Busy);
                };
                p.conn.send(&Message::Challenge(c.clone()));
                p.hello = Some(h);
                p.challenge = Some(c);
            }
            (Message::Proof { mac }, true) => {
                let (Some(h), Some(c), Some(pw)) =
                    (p.hello.clone(), p.challenge.clone(), rules.password)
                else {
                    return Step::Drop;
                };
                if !auth::verify_mac(pw, &c, h.rom_crc, SEAT_REQUEST, &mac) {
                    return refuse(p, RejectReason::Password);
                }
                return Step::Admit(p, h);
            }
            _ => return Step::Drop,
        }
    }
    if p.conn.closed || p.since.elapsed() >= HANDSHAKE_TIMEOUT {
        Step::Drop
    } else {
        Step::Keep(p)
    }
}

/// A seated guest, as seen by the host.
pub struct Peer {
    /// Seat number (1..).
    pub seat: u8,
    /// Player name.
    pub name: String,
    /// Control connection.
    pub conn: Conn,
    /// Address of the remote end.
    pub ip: IpAddr,
    /// UDP address learned from the peer's packets.
    pub udp: Option<SocketAddr>,
    seen: Instant,
    warned: bool,
    /// The peer was sent the current start.
    pub started: bool,
    /// The peer confirmed the start; its inputs are accepted.
    pub live: bool,
}

/// What a peer's connection delivered.
pub enum PeerNews {
    /// The peer left or failed.
    Gone(u8),
    /// A checksum report: (seat, frame, crc).
    Crc(u8, u32, u32),
}

impl Peer {
    /// Seats a handshaken connection.
    pub fn new(seat: u8, name: String, p: Pending) -> Self {
        Self {
            seat,
            name,
            conn: p.conn,
            ip: p.ip,
            udp: None,
            seen: Instant::now(),
            warned: false,
            started: false,
            live: false,
        }
    }

    /// Records that something arrived from the peer.
    pub fn touch(&mut self) {
        self.seen = Instant::now();
        self.warned = false;
    }

    /// Reads the control connection.
    pub fn poll(&mut self) -> Vec<PeerNews> {
        self.conn.flush();
        let msgs = match self.conn.poll() {
            Ok(m) => m,
            Err(_) => return vec![PeerNews::Gone(self.seat)],
        };
        if !msgs.is_empty() {
            self.touch();
        }
        let mut news = Vec::new();
        for m in msgs {
            match m {
                Message::Bye => news.push(PeerNews::Gone(self.seat)),
                Message::CrcReport { frame, crc } => {
                    news.push(PeerNews::Crc(self.seat, frame, crc))
                }
                _ => {}
            }
        }
        if self.conn.closed {
            news.push(PeerNews::Gone(self.seat));
        }
        news
    }

    /// Silence check (N9): `Some(true)` when the peer must be dropped,
    /// `Some(false)` the first time it is worth a warning.
    pub fn silence(&mut self, t: &Timing) -> Option<bool> {
        let idle = self.seen.elapsed();
        if idle > t.drop {
            Some(true)
        } else if idle > t.warn && !self.warned {
            self.warned = true;
            Some(false)
        } else {
            None
        }
    }
}
