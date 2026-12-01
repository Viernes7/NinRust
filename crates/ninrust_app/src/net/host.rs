//! Host side of a session: accepts players, serves the shared state and
//! relays inputs between guests (star topology).

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use super::discovery::Announcer;
use super::link::{
    CRC_INTERVAL, CrcCheck, InputBook, MAX_SEATS, PUNCH, punch_packet, start_lockstep,
};
use super::proto::{ControlKind, Hello, Message, RejectReason, StateBlob, split_state};
use super::seats::{Conn, Peer, PeerNews, Pending, Rules, Step, handshake};
use super::session::{Cmd, EndReason, HostConfig, NetEvent, PlayerInfo, Shared};
use crate::error::{AppError, AppResult};

const RESEND: Duration = Duration::from_millis(100);
const KEEPALIVE: Duration = Duration::from_millis(500);

pub(crate) struct Host {
    sh: Shared,
    cfg: HostConfig,
    listener: TcpListener,
    udp: UdpSocket,
    local: SocketAddr,
    pending: Vec<Pending>,
    peers: Vec<Peer>,
    announcer: Option<Announcer>,
    book: InputBook,
    crc: CrcCheck,
    running: bool,
    base: u32,
    local_next: u32,
    capture_pending: bool,
    last_resend: Instant,
    last_keep: Instant,
}

fn io_err(what: &str, e: std::io::Error) -> AppError {
    AppError::Usage(format!("{what}: {e}"))
}

impl Host {
    pub fn bind(cfg: HostConfig, sh: Shared) -> AppResult<Self> {
        if !(1..=MAX_SEATS as u8).contains(&cfg.max_players) {
            return Err(AppError::Usage("Invalid number of players.".into()));
        }
        let listener = TcpListener::bind(cfg.bind).map_err(|e| io_err("Cannot open game", e))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| io_err("Cannot configure socket", e))?;
        let local = listener
            .local_addr()
            .map_err(|e| io_err("Cannot read address", e))?;
        let udp = UdpSocket::bind(local).map_err(|e| io_err("Cannot open UDP port", e))?;
        udp.set_nonblocking(true)
            .map_err(|e| io_err("Cannot configure socket", e))?;
        let now = Instant::now();
        let mut host = Self {
            sh,
            cfg,
            listener,
            udp,
            local,
            pending: Vec::new(),
            peers: Vec::new(),
            announcer: None,
            book: InputBook::default(),
            crc: CrcCheck::default(),
            running: false,
            base: 0,
            local_next: 0,
            capture_pending: false,
            last_resend: now,
            last_keep: now,
        };
        host.sync_announcer();
        host.publish_players();
        Ok(host)
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    pub fn run(mut self) {
        while self.drain_cmds() {
            self.accept();
            self.step_pending();
            self.step_peers();
            self.recv_udp();
            self.timers();
            std::thread::sleep(Duration::from_millis(2));
        }
        for p in &mut self.peers {
            p.conn.send(&Message::Bye);
        }
        if self.running {
            self.sh.emu.end();
        }
        self.sh.emit(NetEvent::Ended(EndReason::Left));
    }

    fn drain_cmds(&mut self) -> bool {
        loop {
            match self.sh.rx.try_recv() {
                Ok(Cmd::Leave) | Err(TryRecvError::Disconnected) => return false,
                Err(TryRecvError::Empty) => return true,
                Ok(Cmd::Local(mask)) => self.local_input(mask),
                Ok(Cmd::Frame(f, crc)) => self.frame_done(f, crc),
                Ok(Cmd::State(f, s, sram)) => self.state_captured(f, s, sram),
                Ok(Cmd::Resync) => {
                    for p in &mut self.peers {
                        p.conn.send(&Message::Control(ControlKind::Resync));
                    }
                    self.request_capture();
                }
            }
        }
    }

    fn request_capture(&mut self) {
        if !self.capture_pending && !self.peers.is_empty() {
            self.capture_pending = true;
            self.sh.emu.capture_state();
        }
    }

    fn publish_players(&self) {
        let mut list = vec![PlayerInfo {
            seat: 0,
            name: self.cfg.name.clone(),
            local: true,
        }];
        for p in &self.peers {
            list.push(PlayerInfo {
                seat: p.seat,
                name: p.name.clone(),
                local: false,
            });
        }
        self.sh.publish(list);
    }

    fn free_seat(&self) -> Option<u8> {
        (1..self.cfg.max_players).find(|s| self.peers.iter().all(|p| p.seat != *s))
    }

    fn sync_announcer(&mut self) {
        let players = 1 + self.peers.len() as u8;
        if players >= self.cfg.max_players {
            self.announcer = None;
        } else if let Some(a) = &self.announcer {
            a.update(|x| x.players = players);
        } else {
            self.announcer = self.cfg.start_announcer(players, self.local.port());
        }
    }

    fn accept(&mut self) {
        loop {
            match self.listener.accept() {
                Ok((stream, addr)) => {
                    if let Ok(conn) = Conn::new(stream) {
                        self.pending.push(Pending::new(conn, addr.ip()));
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    }

    fn step_pending(&mut self) {
        let password = self.cfg.password.clone();
        for p in std::mem::take(&mut self.pending) {
            let rules = Rules {
                rom_crc: self.cfg.rom_crc,
                rom_len: self.cfg.rom_len,
                password: password.as_deref(),
                seat_free: self.free_seat().is_some(),
            };
            match handshake(p, &rules) {
                Step::Keep(p) => self.pending.push(p),
                Step::Admit(p, h) => self.admit(p, h),
                Step::Drop => {}
            }
        }
    }

    fn admit(&mut self, mut p: Pending, h: Hello) {
        let Some(seat) = self.free_seat() else {
            p.conn.send(&Message::Reject {
                reason: RejectReason::Full,
            });
            return;
        };
        p.conn.send(&Message::Welcome {
            seat,
            delay: self.cfg.delay,
            players: self.peers.len() as u8 + 2,
        });
        let name: String = h.name.chars().take(32).collect();
        self.peers.push(Peer::new(seat, name.clone(), p));
        self.sh.emit(NetEvent::PlayerJoined { seat, name });
        self.publish_players();
        self.sync_announcer();
        self.request_capture();
    }

    fn step_peers(&mut self) {
        let news: Vec<PeerNews> = self.peers.iter_mut().flat_map(Peer::poll).collect();
        let mut gone = Vec::new();
        for n in news {
            match n {
                PeerNews::Gone(seat) => gone.push(seat),
                PeerNews::Crc(seat, frame, crc) => {
                    if let Some(f) = self.crc.add_other(seat, frame, crc) {
                        self.sh.emit(NetEvent::Desync { frame: f });
                    }
                }
            }
        }
        gone.dedup();
        for seat in gone {
            self.drop_peer(seat);
        }
    }

    fn drop_peer(&mut self, seat: u8) {
        let Some(i) = self.peers.iter().position(|p| p.seat == seat) else {
            return;
        };
        let p = self.peers.remove(i);
        self.sh.emit(NetEvent::PlayerLeft { seat, name: p.name });
        self.publish_players();
        self.sync_announcer();
        if self.running {
            self.fill_vacant(self.local_next.saturating_sub(1));
        }
    }

    fn active(&self, seat: u8) -> bool {
        self.peers.iter().any(|p| p.seat == seat && p.started)
    }

    /// Zero input for every seat nobody plays, up to `upto`.
    fn fill_vacant(&mut self, upto: u32) {
        for seat in 1..self.cfg.max_players {
            if self.active(seat) {
                continue;
            }
            let fresh = self.book.fill_zero(seat, self.base, upto);
            for (f, m) in &fresh {
                self.sh.emu.input(*f, seat, *m);
            }
            if !fresh.is_empty() {
                self.send_packet(seat);
            }
        }
    }

    fn state_captured(&mut self, frame: u32, state: Vec<u8>, sram: Option<Vec<u8>>) {
        self.capture_pending = false;
        if self.peers.is_empty() {
            return;
        }
        let blob = StateBlob { frame, state, sram };
        let parts = split_state(&blob);
        for p in &mut self.peers {
            for m in &parts {
                p.conn.send(m);
            }
            p.conn.send(&Message::Control(ControlKind::Start));
            p.started = true;
            p.live = false;
        }
        if self.running {
            self.sh.emu.end();
        }
        self.sh.emu.load_state(frame, blob.state, blob.sram);
        self.local_next = start_lockstep(&*self.sh.emu, &mut self.book, frame, self.cfg.delay);
        self.base = frame;
        self.running = true;
        self.crc.clear();
        self.sh.emit(NetEvent::Started { frame });
        self.fill_vacant(self.local_next.saturating_sub(1));
    }

    fn local_input(&mut self, mask: u16) {
        if !self.running {
            return;
        }
        let f = self.local_next;
        self.local_next += 1;
        self.book.record(0, f, &[mask]);
        self.sh.emu.input(f, 0, mask);
        self.fill_vacant(f);
        self.send_packet(0);
    }

    fn frame_done(&mut self, frame: u32, crc: u32) {
        if !self.running || frame % CRC_INTERVAL != 0 {
            return;
        }
        if let Some(f) = self.crc.add_own(frame, crc) {
            self.sh.emit(NetEvent::Desync { frame: f });
        }
        for p in self.peers.iter_mut().filter(|p| p.started) {
            p.conn.send(&Message::CrcReport { frame, crc });
        }
    }

    /// Sends the latest inputs of `seat` to every live guest but its owner.
    fn send_packet(&self, seat: u8) {
        let Some(msg) = self.book.packet(seat) else {
            return;
        };
        let bytes = msg.encode();
        for p in self.peers.iter().filter(|p| p.live && p.seat != seat) {
            if let Some(to) = p.udp {
                let _ = self.udp.send_to(&bytes, to);
            }
        }
    }

    fn recv_udp(&mut self) {
        let mut buf = [0u8; 2048];
        loop {
            let (n, from) = match self.udp.recv_from(&mut buf) {
                Ok(v) => v,
                Err(e) if e.kind() == ErrorKind::ConnectionReset => continue,
                Err(_) => break,
            };
            let Ok(Message::InputPacket {
                seat,
                first_frame,
                masks,
            }) = Message::decode(&buf[..n])
            else {
                continue;
            };
            let Some(p) = self
                .peers
                .iter_mut()
                .find(|p| p.seat == seat && p.ip == from.ip())
            else {
                continue;
            };
            p.touch();
            p.udp = Some(from);
            if first_frame == PUNCH {
                p.live = p.started;
                continue;
            }
            if !p.live || !self.running {
                continue;
            }
            let fresh = self.book.record(seat, first_frame, &masks);
            for (f, m) in &fresh {
                self.sh.emu.input(*f, seat, *m);
            }
            if !fresh.is_empty() {
                self.send_packet(seat);
            }
        }
    }

    fn timers(&mut self) {
        let t = self.cfg.timing;
        let mut dead = Vec::new();
        for p in &mut self.peers {
            match p.silence(&t) {
                Some(true) => dead.push(p.seat),
                Some(false) => self.sh.emit(NetEvent::Stalled { seat: p.seat }),
                None => {}
            }
        }
        for seat in dead {
            self.drop_peer(seat);
        }
        if self.last_resend.elapsed() >= RESEND {
            self.last_resend = Instant::now();
            if self.running {
                for seat in 0..self.cfg.max_players {
                    self.send_packet(seat);
                }
            }
        }
        if self.last_keep.elapsed() >= KEEPALIVE {
            self.last_keep = Instant::now();
            let ka = punch_packet(0);
            for to in self.peers.iter().filter_map(|p| p.udp) {
                let _ = self.udp.send_to(&ka, to);
            }
        }
    }
}
