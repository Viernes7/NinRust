//! Lockstep netplay over 127.0.0.1 with real emulation threads: every node
//! must produce the same frame checksums, also after a mid-game join.

use ninrust_app::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ninrust_app::emu::factory::create_system;
use ninrust_app::emu::{EmuCommand, EmuEvent, EmuHandle, EmuSender};
use ninrust_app::net::{
    AnnounceMode, EmuLink, EndReason, HostConfig, JoinConfig, NetEvent, NetSession, Timing,
};
use ninrust_app::rom::load_rom;
use ninrust_core::SystemKind;
use ninrust_core::crc32::crc32;

const USER_BIN: &str =
    r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin";
const DELAY: u8 = 2;
const LIMIT: Duration = Duration::from_secs(30);

/// Forwards session requests to a real emulation thread.
struct Link(EmuSender);

impl EmuLink for Link {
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

struct Rom {
    path: PathBuf,
    crc: u32,
    len: u32,
}

fn rom_at(path: PathBuf) -> Option<Rom> {
    let bytes = std::fs::read(&path).ok()?;
    Some(Rom {
        crc: crc32(&bytes),
        len: bytes.len() as u32,
        path,
    })
}

fn free_rom() -> Rom {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_roms/nes/nestest.nes");
    rom_at(p).expect("free test ROM present")
}

fn user_rom(rel: &str) -> Option<Rom> {
    rom_at(Path::new(USER_BIN).join(rel))
}

/// One participant: emulation thread, session and the observed checksums.
struct Node {
    emu: EmuHandle,
    session: NetSession,
    rng: u64,
    crcs: BTreeMap<u32, u32>,
    frames: u32,
    events: Vec<NetEvent>,
}

impl Node {
    fn start(rom: &Rom, make: impl FnOnce(Box<dyn EmuLink>) -> NetSession, seed: u64) -> Node {
        let loaded = load_rom(&rom.path).expect("rom loads");
        let system = create_system(&loaded).expect("core builds");
        let emu = EmuHandle::spawn(system, None, None).expect("emu thread");
        let session = make(Box::new(Link(emu.sender())));
        Node {
            emu,
            session,
            rng: seed,
            crcs: BTreeMap::new(),
            frames: 0,
            events: Vec::new(),
        }
    }

    fn host(rom: &Rom, max_players: u8) -> Node {
        let cfg = HostConfig {
            bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            name: "Host".into(),
            party: "Loopback".into(),
            password: None,
            system: SystemKind::Nes,
            rom_crc: rom.crc,
            rom_len: rom.len,
            max_players,
            delay: DELAY,
            announce: AnnounceMode::Off,
            timing: Timing::default(),
        };
        Node::start(
            rom,
            |l| NetSession::host(cfg, l).expect("host session"),
            0x1111,
        )
    }

    fn guest(rom: &Rom, target: SocketAddr, seed: u64) -> Node {
        let cfg = JoinConfig {
            target,
            password: None,
            rom_crc: rom.crc,
            rom_len: rom.len,
            name: format!("Guest{seed}"),
        };
        Node::start(
            rom,
            |l| NetSession::join(cfg, l).expect("join session"),
            seed,
        )
    }

    fn mask(&mut self) -> u16 {
        self.rng = self
            .rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let r = (self.rng >> 33) as u32;
        // Fixed pseudo-random pad: some frames release everything.
        if r % 4 == 0 {
            0
        } else {
            (r >> 4) as u16 & 0xFF
        }
    }

    /// Drains emulator and session events; one `send_local` per `NetFrame`.
    fn pump(&mut self) {
        while let Some(e) = self.emu.try_event() {
            match e {
                EmuEvent::NetFrame { frame, crc } => {
                    self.crcs.insert(frame, crc);
                    self.frames += 1;
                    self.session.frame_done(frame, crc);
                    let m = self.mask();
                    self.session.send_local(m);
                }
                EmuEvent::StateCaptured { frame, state, sram } => {
                    self.session.state_captured(frame, state, sram);
                }
                _ => {}
            }
        }
        while let Some(e) = self.session.poll_event() {
            self.events.push(e);
        }
    }

    fn started_at(&self) -> Option<u32> {
        self.events.iter().find_map(|e| match e {
            NetEvent::Started { frame } => Some(*frame),
            _ => None,
        })
    }

    fn desync(&self) -> bool {
        self.events
            .iter()
            .any(|e| matches!(e, NetEvent::Desync { .. }))
    }

    fn addr(&self) -> SocketAddr {
        self.session.local_addr().expect("bound address")
    }

    fn ended(&self) -> Option<EndReason> {
        self.events.iter().find_map(|e| match e {
            NetEvent::Ended(r) => Some(*r),
            _ => None,
        })
    }
}

/// Pumps every node until `done` holds; fails after the time limit.
fn run_until(nodes: &mut [&mut Node], what: &str, mut done: impl FnMut(&[&mut Node]) -> bool) {
    let end = Instant::now() + LIMIT;
    loop {
        for n in nodes.iter_mut() {
            n.pump();
        }
        if done(nodes) {
            return;
        }
        assert!(Instant::now() < end, "timeout waiting for: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Frames recorded by every node must carry the same checksum; returns how
/// many frames at or after `from` are shared by all of them.
fn assert_same_crcs(nodes: &[&mut Node], from: u32) -> usize {
    let first = &nodes[0].crcs;
    let mut shared = 0;
    for (frame, crc) in first.range(from..) {
        let others: Vec<_> = nodes[1..].iter().map(|n| n.crcs.get(frame)).collect();
        if others.iter().any(Option::is_none) {
            continue;
        }
        shared += 1;
        for (i, o) in others.iter().enumerate() {
            assert_eq!(
                *o,
                Some(crc),
                "CRC differs at frame {frame} (node {})",
                i + 1
            );
        }
    }
    shared
}

#[test]
fn host_and_guest_agree_for_300_frames() {
    let rom = free_rom();
    let mut h = Node::host(&rom, 2);
    let mut g = Node::guest(&rom, h.addr(), 0x2222);
    run_until(&mut [&mut h, &mut g], "300 frames on both", |n| {
        n.iter()
            .all(|x| x.started_at().is_some() && x.frames >= 300)
    });
    let shared = assert_same_crcs(&[&mut h, &mut g], 0);
    assert!(shared >= 250, "only {shared} shared frames");
    assert!(!h.desync() && !g.desync());
}

#[test]
fn guest_joining_at_frame_120_agrees_afterwards() {
    let rom = free_rom();
    let mut h = Node::host(&rom, 2);
    let end = Instant::now() + LIMIT;
    while h.emu.with_frame(|f| f.number).unwrap_or(0) < 120 {
        assert!(Instant::now() < end, "host never reached frame 120");
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut g = Node::guest(&rom, h.addr(), 0x3333);
    run_until(&mut [&mut h, &mut g], "guest started", |n| {
        n[1].started_at().is_some()
    });
    let start = g.started_at().unwrap_or(0);
    assert!(start >= 100, "state frame {start} is not mid-game");
    let (h0, g0) = (h.frames, g.frames);
    run_until(&mut [&mut h, &mut g], "120 frames after join", |n| {
        n[0].frames >= h0 + 120 && n[1].frames >= g0 + 120
    });
    let shared = assert_same_crcs(&[&mut h, &mut g], start);
    assert!(shared >= 100, "only {shared} shared frames after the join");
    assert!(!h.desync() && !g.desync());
}

#[test]
fn host_keeps_running_after_guest_leaves() {
    let rom = free_rom();
    let mut h = Node::host(&rom, 2);
    let mut g = Node::guest(&rom, h.addr(), 0x4444);
    run_until(&mut [&mut h, &mut g], "60 frames", |n| {
        n.iter().all(|x| x.frames >= 60)
    });
    g.session.leave();
    let after_leave = h.frames;
    run_until(&mut [&mut h, &mut g], "host advances 90 more frames", |n| {
        n[0].frames >= after_leave + 90
    });
    assert!(
        h.events
            .iter()
            .any(|e| matches!(e, NetEvent::PlayerLeft { seat: 1, .. }))
    );
}

#[test]
fn guest_ends_when_host_leaves() {
    let rom = free_rom();
    let mut h = Node::host(&rom, 2);
    let mut g = Node::guest(&rom, h.addr(), 0x5555);
    run_until(&mut [&mut h, &mut g], "60 frames", |n| {
        n.iter().all(|x| x.frames >= 60)
    });
    h.session.leave();
    run_until(&mut [&mut h, &mut g], "guest receives Ended", |n| {
        n[1].ended().is_some()
    });
    assert_eq!(g.ended(), Some(EndReason::HostLeft));
}

#[test]
#[ignore = "needs the user's Micro Mages ROM"]
fn four_players_agree_for_600_frames() {
    let Some(rom) = user_rom(r"Games_nes\MicroMages.nes") else {
        eprintln!("skipped: Micro Mages missing");
        return;
    };
    let mut h = Node::host(&rom, 4);
    let mut g1 = Node::guest(&rom, h.addr(), 0x6001);
    run_until(&mut [&mut h, &mut g1], "guest 1 started", |n| {
        n[1].started_at().is_some()
    });
    let mut g2 = Node::guest(&rom, h.addr(), 0x6002);
    run_until(&mut [&mut h, &mut g1, &mut g2], "guest 2 started", |n| {
        n[2].started_at().is_some()
    });
    let mut g3 = Node::guest(&rom, h.addr(), 0x6003);
    run_until(
        &mut [&mut h, &mut g1, &mut g2, &mut g3],
        "guest 3 started",
        |n| n[3].started_at().is_some(),
    );
    let base: Vec<u32> = [&h, &g1, &g2, &g3].iter().map(|n| n.frames).collect();
    run_until(
        &mut [&mut h, &mut g1, &mut g2, &mut g3],
        "600 frames after the last join",
        |n| n.iter().zip(&base).all(|(x, b)| x.frames >= b + 600),
    );
    let from = g3.started_at().unwrap_or(0);
    let shared = assert_same_crcs(&[&mut h, &mut g1, &mut g2, &mut g3], from);
    assert!(shared >= 500, "only {shared} shared frames");
}
