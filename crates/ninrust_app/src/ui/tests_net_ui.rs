//! Tests of the network UI rules and glue (no real egui, no sockets).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ninrust_core::SystemKind;

use super::menu_bar::MenuCommand;
use super::net_glue::{NetUi, SenderLink};
use super::net_host::{GameInfo, HostRequest, host_config, max_seats};
use super::net_join::{find_in_recent, game_title, parse_target};
use super::net_status::{RulesInput, Status, blocks, end_text, rules};
use crate::config::RegionChoice;
use crate::emu::{EmuEvent, EmuHandle, test_pattern};
use crate::net::EmuLink;
use crate::net::EndReason;
use crate::net::proto::RejectReason;
use crate::recent::{RecentEntry, RecentList};
use crate::texts;

fn input(system: Option<SystemKind>, has_rom: bool, players: u8) -> RulesInput {
    RulesInput {
        system,
        has_rom,
        players,
        active: false,
        is_host: false,
    }
}

#[test]
fn menu_is_disabled_without_game_or_on_game_boy_family() {
    let none = rules(input(None, false, 1));
    assert!(!none.host && !none.join && !none.close_game);
    assert_eq!(none.reason, Some(texts::NET_NEED_GAME));
    for kind in [
        SystemKind::GameBoy,
        SystemKind::GameBoyColor,
        SystemKind::GameBoyAdvance,
    ] {
        let r = rules(input(Some(kind), true, 2));
        assert!(!r.host && !r.join && !r.leave);
        assert_eq!(r.reason, Some(texts::NET_UNSUPPORTED));
    }
    let one = rules(input(Some(SystemKind::Nes), true, 1));
    assert!(!one.host);
    assert_eq!(one.reason, Some(texts::NET_ONE_PLAYER));
}

#[test]
fn menu_is_enabled_for_supported_systems() {
    for kind in [SystemKind::Nes, SystemKind::Snes, SystemKind::MegaDrive] {
        let r = rules(input(Some(kind), true, 2));
        assert!(r.host && r.join && !r.leave && !r.resync && !r.locked);
        assert!(r.reset && r.save_state && r.close_game);
        assert_eq!(r.reason, None);
    }
}

#[test]
fn active_session_locks_the_game_and_limits_the_host_entries() {
    let mut i = input(Some(SystemKind::Nes), true, 2);
    i.active = true;
    i.is_host = true;
    let host = rules(i);
    assert!(host.locked && host.leave && host.resync && host.reset && host.save_state);
    assert!(!host.host && !host.join && !host.close_game);
    i.is_host = false;
    let guest = rules(i);
    assert!(guest.locked && guest.leave);
    assert!(!guest.resync && !guest.reset && !guest.save_state);
}

#[test]
fn commands_are_blocked_during_a_session() {
    let always = [
        MenuCommand::OpenRom,
        MenuCommand::TogglePause,
        MenuCommand::LoadState,
        MenuCommand::ToggleRecording,
        MenuCommand::PlayReplay,
        MenuCommand::SetRegion(RegionChoice::Auto),
        MenuCommand::CloseGame,
    ];
    for c in always {
        assert!(!blocks(false, false, &c), "{c:?} idle");
        assert!(blocks(true, true, &c), "{c:?} host");
        assert!(blocks(true, false, &c), "{c:?} guest");
    }
    for c in [MenuCommand::Reset, MenuCommand::SaveState] {
        assert!(!blocks(true, true, &c));
        assert!(blocks(true, false, &c));
    }
    assert!(!blocks(true, false, &MenuCommand::SetMuted(true)));
}

#[test]
fn seats_follow_override_and_core_ceiling() {
    assert_eq!(max_seats(2, 4, None), 2);
    assert_eq!(max_seats(2, 4, Some(4)), 4);
    assert_eq!(max_seats(2, 2, Some(4)), 2);
    assert_eq!(max_seats(1, 4, Some(0)), 1);
}

#[test]
fn host_config_copies_the_form_and_clamps_the_delay() {
    let req = HostRequest {
        party: "Room".into(),
        password: Some("pw".into()),
        max_players: 3,
        delay: 99,
    };
    let game = GameInfo {
        system: SystemKind::Nes,
        rom_crc: 7,
        rom_len: 9,
        udp_port: 1000,
        tcp_port: 2000,
    };
    let cfg = host_config(&req, "Me", game);
    assert_eq!(cfg.bind.port(), 2000);
    assert_eq!((cfg.name.as_str(), cfg.party.as_str()), ("Me", "Room"));
    assert_eq!((cfg.max_players, cfg.delay, cfg.rom_crc), (3, 6, 7));
    assert_eq!(cfg.password.as_deref(), Some("pw"));
}

#[test]
fn manual_address_parsing() {
    let a = parse_target("192.168.1.5", 47161).map(|a| a.to_string());
    assert_eq!(a.as_deref(), Some("192.168.1.5:47161"));
    let b = parse_target(" 10.0.0.2:5000 ", 47161).map(|a| a.to_string());
    assert_eq!(b.as_deref(), Some("10.0.0.2:5000"));
    assert!(parse_target("not an ip", 1).is_none());
}

fn entry(path: PathBuf, crc32: u32, title: &str) -> RecentEntry {
    RecentEntry {
        path,
        system: SystemKind::Nes,
        title: title.into(),
        last_played: 1,
        crc32,
    }
}

#[test]
fn rom_is_found_by_crc_among_existing_recent_files() {
    let dir = std::env::temp_dir().join(format!("ninrust-netui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let present = dir.join("a.nes");
    std::fs::write(&present, b"x").expect("write");
    let mut recent = RecentList::new();
    recent.touch(entry(dir.join("gone.nes"), 0xAA, "Gone"));
    recent.touch(entry(present.clone(), 0xBB, "Present"));
    assert_eq!(
        find_in_recent(&recent, 0xBB).map(|e| &e.path),
        Some(&present)
    );
    assert!(find_in_recent(&recent, 0xAA).is_none(), "missing file");
    assert!(find_in_recent(&recent, 0xCC).is_none());
    assert_eq!(game_title(&recent, 0xAA), "Gone");
    assert!(game_title(&recent, 0xCC).contains("000000CC"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn status_lists_waiting_players_and_desync() {
    let mut s = Status::default();
    assert_eq!(s.warning(), None);
    s.waiting = 0b0110;
    assert_eq!(
        s.warning().as_deref(),
        Some("Waiting for players 2, 3\u{2026}")
    );
    s.waiting = 0;
    s.silent = Some(1);
    assert_eq!(s.warning().as_deref(), Some("Waiting for player 2\u{2026}"));
    s.silent = None;
    s.desync = true;
    assert_eq!(s.warning().as_deref(), Some(texts::NET_DESYNC));
}

#[test]
fn every_end_reason_has_text() {
    for r in [
        EndReason::Left,
        EndReason::HostLeft,
        EndReason::TimedOut,
        EndReason::ConnectFailed,
        EndReason::ProtocolError,
        EndReason::Rejected(RejectReason::Password),
        EndReason::Rejected(RejectReason::Full),
    ] {
        assert!(!end_text(r).is_empty());
    }
}

#[test]
fn emu_events_are_claimed_only_when_they_are_lockstep_events() {
    let mut net = NetUi::new();
    assert!(!net.active());
    assert!(net.on_emu_event(&EmuEvent::NetFrame { frame: 1, crc: 2 }, 0));
    assert!(net.on_emu_event(
        &EmuEvent::NetStalled {
            frame: 3,
            missing: 1
        },
        0
    ));
    assert!(net.on_emu_event(
        &EmuEvent::StateCaptured {
            frame: 0,
            state: vec![],
            sram: None
        },
        0
    ));
    assert!(!net.on_emu_event(&EmuEvent::Notice("x".into()), 0));
}

fn wait_event(h: &EmuHandle, want: impl Fn(&EmuEvent) -> bool) -> Option<EmuEvent> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        match h.try_event() {
            Some(e) if want(&e) => return Some(e),
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    None
}

#[test]
fn glue_translates_each_emulink_method() {
    let mut h = EmuHandle::spawn(test_pattern(), None, None).expect("spawn");
    let link = SenderLink(h.sender());
    link.battery_writes(true);
    link.capture_state();
    let captured = wait_event(&h, |e| matches!(e, EmuEvent::StateCaptured { .. }));
    let Some(EmuEvent::StateCaptured { frame, state, sram }) = captured else {
        panic!("no StateCaptured");
    };
    link.begin(2);
    let first = wait_event(&h, |e| matches!(e, EmuEvent::NetFrame { frame: 0, .. }));
    assert!(first.is_some(), "begin did not start lockstep");
    let stalled = wait_event(&h, |e| matches!(e, EmuEvent::NetStalled { frame: 2, .. }));
    assert!(stalled.is_some(), "lockstep should wait for input");
    link.input(2, 0, 0);
    let ran = wait_event(&h, |e| matches!(e, EmuEvent::NetFrame { frame: 2, .. }));
    assert!(ran.is_some(), "input did not release the frame");
    link.load_state(frame, state, sram);
    link.end();
    link.end();
    h.shutdown();
}
