use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ninrust_core::SystemKind;

use super::link::InputBook;
use super::proto::{APP_VERSION, Hello, Message, RejectReason};
use super::seats::Conn;
use super::*;

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Begin(u8),
    Input(u32, u8, u16),
    End,
    Capture,
    Load(u32, Vec<u8>, Option<Vec<u8>>),
    Battery(bool),
}

type Log = Arc<Mutex<Vec<Call>>>;

struct Fake(Log);

impl Fake {
    fn push(&self, c: Call) {
        self.0.lock().unwrap().push(c);
    }
}

impl EmuLink for Fake {
    fn begin(&self, d: u8) {
        self.push(Call::Begin(d));
    }
    fn input(&self, f: u32, p: u8, m: u16) {
        self.push(Call::Input(f, p, m));
    }
    fn end(&self) {
        self.push(Call::End);
    }
    fn capture_state(&self) {
        self.push(Call::Capture);
    }
    fn load_state(&self, f: u32, s: Vec<u8>, r: Option<Vec<u8>>) {
        self.push(Call::Load(f, s, r));
    }
    fn battery_writes(&self, on: bool) {
        self.push(Call::Battery(on));
    }
}

struct Node {
    s: NetSession,
    log: Log,
    seen: Vec<NetEvent>,
    answered: usize,
}

impl Node {
    fn new(make: impl FnOnce(Box<dyn EmuLink>) -> NetSession, log: Log) -> Self {
        let s = make(Box::new(Fake(Arc::clone(&log))));
        Node {
            s,
            log,
            seen: Vec::new(),
            answered: 0,
        }
    }

    fn count(&self, f: impl Fn(&Call) -> bool) -> usize {
        self.log.lock().unwrap().iter().filter(|c| f(c)).count()
    }

    /// Answers every capture request like the UI would.
    fn pump(&mut self) {
        while let Some(e) = self.s.poll_event() {
            self.seen.push(e);
        }
        let n = self.count(|c| *c == Call::Capture);
        while self.answered < n {
            self.answered += 1;
            self.s.state_captured(10, vec![1, 2, 3], Some(vec![9]));
        }
    }

    fn has_event(&self, f: impl Fn(&NetEvent) -> bool) -> bool {
        self.seen.iter().any(f)
    }
}

fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn host_cfg(password: Option<&str>, max_players: u8) -> HostConfig {
    HostConfig {
        bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
        name: "Host".into(),
        party: "Test".into(),
        password: password.map(String::from),
        system: SystemKind::Snes,
        rom_crc: 0x1234,
        rom_len: 1000,
        max_players,
        delay: 2,
        announce: AnnounceMode::Off,
        timing: Timing::default(),
    }
}

fn join_cfg(addr: SocketAddr, password: Option<&str>, crc: u32) -> JoinConfig {
    JoinConfig {
        target: addr,
        password: password.map(String::from),
        rom_crc: crc,
        rom_len: 1000,
        name: "Guest".into(),
    }
}

fn host(cfg: HostConfig) -> Node {
    Node::new(|e| NetSession::host(cfg, e).expect("host"), Log::default())
}

fn guest(addr: SocketAddr, pw: Option<&str>, crc: u32) -> Node {
    Node::new(
        |e| NetSession::join(join_cfg(addr, pw, crc), e).expect("join"),
        Log::default(),
    )
}

fn addr(h: &Node) -> SocketAddr {
    h.s.local_addr().expect("address")
}

fn started(g: &mut Node, h: &mut Node) -> bool {
    until(|| {
        h.pump();
        g.pump();
        g.has_event(|e| matches!(e, NetEvent::Started { .. }))
    })
}

fn rejected(g: &mut Node, h: &mut Node, why: RejectReason) -> bool {
    until(|| {
        h.pump();
        g.pump();
        g.has_event(|e| *e == NetEvent::Ended(EndReason::Rejected(why)))
    })
}

#[test]
fn join_without_password() {
    let mut h = host(host_cfg(None, 2));
    let mut g = guest(addr(&h), None, 0x1234);
    assert!(started(&mut g, &mut h));
    let calls = g.log.lock().unwrap().clone();
    assert_eq!(calls[0], Call::Battery(false));
    assert!(calls.contains(&Call::Load(10, vec![1, 2, 3], Some(vec![9]))));
    assert!(calls.contains(&Call::Begin(2)));
    assert!(until(|| {
        h.pump();
        h.count(|c| *c == Call::Begin(2)) == 1
    }));
    assert_eq!(h.s.players().len(), 2);
    assert!(h.has_event(|e| matches!(e, NetEvent::PlayerJoined { seat: 1, .. })));
}

#[test]
fn join_with_password_and_wrong_password() {
    let mut h = host(host_cfg(Some("secret"), 3));
    let mut ok = guest(addr(&h), Some("secret"), 0x1234);
    assert!(started(&mut ok, &mut h));
    let mut bad = guest(addr(&h), Some("nope"), 0x1234);
    assert!(rejected(&mut bad, &mut h, RejectReason::Password));
    let mut none = guest(addr(&h), None, 0x1234);
    assert!(rejected(&mut none, &mut h, RejectReason::Password));
}

#[test]
fn different_rom_is_rejected() {
    let mut h = host(host_cfg(None, 2));
    let mut g = guest(addr(&h), None, 0x9999);
    assert!(rejected(&mut g, &mut h, RejectReason::RomMismatch));
}

#[test]
fn different_app_version_is_rejected() {
    let h = host(host_cfg(None, 2));
    let stream = TcpStream::connect(addr(&h)).expect("connect");
    let mut c = Conn::new(stream).expect("conn");
    c.send(&Message::Hello(Hello {
        name: "Old".into(),
        rom_crc: 0x1234,
        rom_len: 1000,
        app_version: format!("{APP_VERSION}-other"),
    }));
    let mut got = None;
    assert!(until(|| {
        c.flush();
        if let Ok(m) = c.poll() {
            got = m.into_iter().next();
        }
        got.is_some()
    }));
    assert_eq!(
        got,
        Some(Message::Reject {
            reason: RejectReason::AppVersion
        })
    );
}

#[test]
fn full_game_is_rejected() {
    let mut h = host(host_cfg(None, 2));
    let mut g1 = guest(addr(&h), None, 0x1234);
    assert!(started(&mut g1, &mut h));
    let mut g2 = guest(addr(&h), None, 0x1234);
    assert!(rejected(&mut g2, &mut h, RejectReason::Full));
}

fn trio() -> (Node, Node, Node) {
    let mut h = host(host_cfg(None, 3));
    let mut g1 = guest(addr(&h), None, 0x1234);
    assert!(started(&mut g1, &mut h));
    let mut g2 = guest(addr(&h), None, 0x1234);
    assert!(started(&mut g2, &mut h));
    assert!(until(|| {
        h.pump();
        g1.pump();
        h.count(|c| matches!(c, Call::Begin(_))) == 2
            && g1.count(|c| matches!(c, Call::Begin(_))) == 2
    }));
    // Let the guests' UDP addresses reach the host.
    std::thread::sleep(Duration::from_millis(400));
    (h, g1, g2)
}

#[test]
fn inputs_are_relayed_once_between_three_players() {
    let (mut h, mut g1, mut g2) = trio();
    h.s.send_local(0x11);
    g1.s.send_local(0x22);
    g2.s.send_local(0x33);
    let all = [(0u8, 0x11u16), (1, 0x22), (2, 0x33)];
    for n in [&mut h, &mut g1, &mut g2] {
        assert!(until(|| {
            all.iter()
                .all(|(s, m)| n.count(|c| *c == Call::Input(12, *s, *m)) >= 1)
        }));
    }
    // Redundancy and resends must not repeat an input.
    std::thread::sleep(Duration::from_millis(400));
    for n in [&h, &g1, &g2] {
        for (s, m) in all {
            assert_eq!(n.count(|c| *c == Call::Input(12, s, m)), 1);
        }
    }
}

#[test]
fn leaving_guest_sends_zero_input_forever() {
    let (mut h, mut g1, mut g2) = trio();
    g2.s.leave();
    assert!(until(|| {
        h.pump();
        h.has_event(|e| matches!(e, NetEvent::PlayerLeft { seat: 2, .. }))
    }));
    h.s.send_local(0x44);
    assert!(until(|| h.count(|c| *c == Call::Input(12, 2, 0)) == 1));
    assert!(until(|| g1.count(|c| *c == Call::Input(12, 2, 0)) == 1));
    assert_eq!(h.s.players().len(), 2);
    g1.pump();
}

#[test]
fn host_leaving_ends_the_guest() {
    let mut h = host(host_cfg(None, 2));
    let mut g = guest(addr(&h), None, 0x1234);
    assert!(started(&mut g, &mut h));
    h.s.leave();
    assert!(until(|| {
        g.pump();
        g.has_event(|e| *e == NetEvent::Ended(EndReason::HostLeft))
    }));
}

#[test]
fn different_crc_reports_desync() {
    let (mut h, g1, _g2) = trio();
    h.s.frame_done(60, 111);
    g1.s.frame_done(60, 222);
    assert!(until(|| {
        h.pump();
        h.has_event(|e| *e == NetEvent::Desync { frame: 60 })
    }));
    h.s.frame_done(120, 5);
    g1.s.frame_done(120, 5);
    std::thread::sleep(Duration::from_millis(200));
    h.pump();
    assert!(!h.has_event(|e| *e == NetEvent::Desync { frame: 120 }));
}

#[test]
fn silent_guest_is_warned_then_dropped() {
    let mut cfg = host_cfg(None, 2);
    cfg.timing = Timing {
        warn: Duration::from_millis(300),
        drop: Duration::from_millis(900),
    };
    let mut h = host(cfg);
    let stream = TcpStream::connect(addr(&h)).expect("connect");
    let mut c = Conn::new(stream).expect("conn");
    c.send(&Message::Hello(Hello {
        name: "Mute".into(),
        rom_crc: 0x1234,
        rom_len: 1000,
        app_version: APP_VERSION.into(),
    }));
    assert!(until(|| {
        h.pump();
        h.has_event(|e| matches!(e, NetEvent::PlayerLeft { seat: 1, .. }))
    }));
    assert!(h.has_event(|e| *e == NetEvent::Stalled { seat: 1 }));
}

#[test]
fn input_book_ignores_duplicates() {
    let mut b = InputBook::default();
    assert_eq!(b.record(1, 5, &[1, 2]).len(), 2);
    assert_eq!(b.record(1, 5, &[1, 2]).len(), 0);
    assert_eq!(b.record(1, 6, &[2, 3]), vec![(7, 3)]);
    assert_eq!(b.fill_zero(1, 0, 9), vec![(8, 0), (9, 0)]);
}
