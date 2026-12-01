//! Guest side of a session: joins a host, loads the shared state and
//! exchanges inputs with the host only.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use super::auth;
use super::link::{CRC_INTERVAL, CrcCheck, InputBook, PUNCH, punch_packet, start_lockstep};
use super::proto::{
    APP_VERSION, Challenge, ControlKind, Hello, Message, StateAssembler, StateBlob,
};
use super::seats::Conn;
use super::session::{
    Cmd, EndReason, JoinConfig, NetEvent, PlayerInfo, SEAT_REQUEST, Shared, Timing,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const RESEND: Duration = Duration::from_millis(100);

pub(crate) struct Guest {
    sh: Shared,
    cfg: JoinConfig,
    timing: Timing,
    book: InputBook,
    crc: CrcCheck,
    assembler: StateAssembler,
    state: Option<StateBlob>,
    seat: Option<u8>,
    delay: u8,
    running: bool,
    local_next: u32,
    seen: Instant,
    warned: bool,
    last_send: Instant,
    last_punch: Instant,
    pending_crc: Vec<(u32, u32)>,
}

impl Guest {
    pub fn new(cfg: JoinConfig, sh: Shared, timing: Timing) -> Self {
        Self {
            sh,
            cfg,
            timing,
            book: InputBook::default(),
            crc: CrcCheck::default(),
            assembler: StateAssembler::new(),
            state: None,
            seat: None,
            delay: 0,
            running: false,
            local_next: 0,
            seen: Instant::now(),
            warned: false,
            last_send: Instant::now(),
            last_punch: Instant::now(),
            pending_crc: Vec::new(),
        }
    }

    fn fail(&self, msg: String, reason: EndReason) {
        self.sh.emit(NetEvent::Error(msg));
        self.sh.emit(NetEvent::Ended(reason));
    }

    pub fn run(mut self) {
        let stream = match TcpStream::connect_timeout(&self.cfg.target, CONNECT_TIMEOUT) {
            Ok(s) => s,
            Err(e) => {
                return self.fail(
                    format!("Cannot reach the game: {e}"),
                    EndReason::ConnectFailed,
                );
            }
        };
        let any = if self.cfg.target.is_ipv4() {
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
        } else {
            SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))
        };
        let udp = UdpSocket::bind(any).and_then(|u| u.set_nonblocking(true).map(|_| u));
        let (mut conn, udp) = match (Conn::new(stream), udp) {
            (Ok(c), Ok(u)) => (c, u),
            _ => return self.fail("Cannot open sockets.".into(), EndReason::ConnectFailed),
        };
        conn.send(&Message::Hello(Hello {
            name: self.cfg.name.clone(),
            rom_crc: self.cfg.rom_crc,
            rom_len: self.cfg.rom_len,
            app_version: APP_VERSION.into(),
        }));
        let reason = self.main_loop(&mut conn, &udp);
        if reason == EndReason::Left {
            conn.send(&Message::Bye);
        }
        if self.running {
            self.sh.emu.end();
        }
        self.sh.emit(NetEvent::Ended(reason));
    }

    fn main_loop(&mut self, conn: &mut Conn, udp: &UdpSocket) -> EndReason {
        loop {
            if let Some(r) = self.drain_cmds(udp) {
                return r;
            }
            for (frame, crc) in std::mem::take(&mut self.pending_crc) {
                conn.send(&Message::CrcReport { frame, crc });
            }
            conn.flush();
            match conn.poll() {
                Ok(msgs) => {
                    if !msgs.is_empty() {
                        self.touch();
                    }
                    for m in msgs {
                        if let Some(r) = self.on_message(conn, m) {
                            return r;
                        }
                    }
                    if conn.closed {
                        return EndReason::HostLeft;
                    }
                }
                Err(_) => return EndReason::ProtocolError,
            }
            self.recv_udp(udp);
            if let Some(r) = self.timers(udp) {
                return r;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn touch(&mut self) {
        self.seen = Instant::now();
        self.warned = false;
    }

    fn drain_cmds(&mut self, udp: &UdpSocket) -> Option<EndReason> {
        loop {
            match self.sh.rx.try_recv() {
                Ok(Cmd::Leave) | Err(TryRecvError::Disconnected) => return Some(EndReason::Left),
                Err(TryRecvError::Empty) => return None,
                Ok(Cmd::Local(mask)) => self.local_input(mask, udp),
                Ok(Cmd::Frame(f, crc)) => self.frame_done(f, crc),
                Ok(Cmd::State(..) | Cmd::Resync) => {}
            }
        }
    }

    fn on_message(&mut self, conn: &mut Conn, m: Message) -> Option<EndReason> {
        match m {
            Message::Challenge(c) => self.prove(conn, &c),
            Message::Reject { reason } => return Some(EndReason::Rejected(reason)),
            Message::Welcome { seat, delay, .. } => self.welcome(seat, delay),
            Message::StateBlob(b) => self.state = Some(b),
            Message::StateChunk(c) => match self.assembler.push(c) {
                Ok(Some(b)) => self.state = Some(b),
                Ok(None) => {}
                Err(_) => return Some(EndReason::ProtocolError),
            },
            Message::Control(ControlKind::Start) => self.start(),
            Message::Control(ControlKind::Resync) => {
                if self.running {
                    self.sh.emu.end();
                    self.running = false;
                }
            }
            Message::CrcReport { frame, crc } => {
                if let Some(f) = self.crc.add_other(0, frame, crc) {
                    self.sh.emit(NetEvent::Desync { frame: f });
                }
            }
            Message::Bye => return Some(EndReason::HostLeft),
            _ => {}
        }
        None
    }

    fn prove(&self, conn: &mut Conn, c: &Challenge) {
        let pw = self.cfg.password.as_deref().unwrap_or("");
        let mac = auth::compute_mac(pw, c, self.cfg.rom_crc, SEAT_REQUEST);
        conn.send(&Message::Proof { mac });
    }

    fn welcome(&mut self, seat: u8, delay: u8) {
        self.seat = Some(seat);
        self.delay = delay;
        self.sh.publish(vec![
            PlayerInfo {
                seat: 0,
                name: "Host".into(),
                local: false,
            },
            PlayerInfo {
                seat,
                name: self.cfg.name.clone(),
                local: true,
            },
        ]);
        self.sh.emit(NetEvent::PlayerJoined {
            seat,
            name: self.cfg.name.clone(),
        });
    }

    fn start(&mut self) {
        let Some(blob) = self.state.take() else {
            return;
        };
        self.sh.emu.battery_writes(false);
        if self.running {
            self.sh.emu.end();
        }
        let frame = blob.frame;
        self.sh.emu.load_state(frame, blob.state, blob.sram);
        self.local_next = start_lockstep(&*self.sh.emu, &mut self.book, frame, self.delay);
        self.running = true;
        self.crc.clear();
        self.last_send = Instant::now() - RESEND;
        self.sh.emit(NetEvent::Started { frame });
    }

    fn local_input(&mut self, mask: u16, udp: &UdpSocket) {
        let (true, Some(seat)) = (self.running, self.seat) else {
            return;
        };
        let f = self.local_next;
        self.local_next += 1;
        self.book.record(seat, f, &[mask]);
        self.sh.emu.input(f, seat, mask);
        self.send_inputs(udp);
    }

    fn send_inputs(&self, udp: &UdpSocket) {
        if let Some(msg) = self.seat.and_then(|s| self.book.packet(s)) {
            let _ = udp.send_to(&msg.encode(), self.cfg.target);
        }
    }

    fn frame_done(&mut self, frame: u32, crc: u32) {
        if !self.running || frame % CRC_INTERVAL != 0 {
            return;
        }
        if let Some(f) = self.crc.add_own(frame, crc) {
            self.sh.emit(NetEvent::Desync { frame: f });
        }
        self.pending_crc.push((frame, crc));
    }

    fn recv_udp(&mut self, udp: &UdpSocket) {
        let mut buf = [0u8; 2048];
        while let Ok((n, from)) = udp.recv_from(&mut buf) {
            if from != self.cfg.target {
                continue;
            }
            let Ok(Message::InputPacket {
                seat,
                first_frame,
                masks,
            }) = Message::decode(&buf[..n])
            else {
                continue;
            };
            self.touch();
            if first_frame == PUNCH || !self.running || Some(seat) == self.seat {
                continue;
            }
            for (f, m) in self.book.record(seat, first_frame, &masks) {
                self.sh.emu.input(f, seat, m);
            }
        }
    }

    fn timers(&mut self, udp: &UdpSocket) -> Option<EndReason> {
        let idle = self.seen.elapsed();
        if idle > self.timing.drop {
            return Some(EndReason::TimedOut);
        }
        if idle > self.timing.warn && !self.warned {
            self.warned = true;
            self.sh.emit(NetEvent::Stalled { seat: 0 });
        }
        let seat = self.seat?;
        if self.last_punch.elapsed() >= RESEND {
            self.last_punch = Instant::now();
            let _ = udp.send_to(&punch_packet(seat), self.cfg.target);
        }
        if self.running && self.last_send.elapsed() >= RESEND {
            self.last_send = Instant::now();
            self.send_inputs(udp);
        }
        None
    }
}
