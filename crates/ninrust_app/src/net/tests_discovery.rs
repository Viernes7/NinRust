use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use ninrust_core::SystemKind;

use super::discovery::*;
use super::proto::{APP_VERSION, Announce};

fn announce(port: u16) -> Announce {
    Announce {
        party: "Test".into(),
        has_password: false,
        system: SystemKind::Snes,
        rom_crc: 5,
        rom_len: 6,
        players: 1,
        max_players: 2,
        tcp_port: port,
        app_version: APP_VERSION.into(),
    }
}

fn local() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
}

fn wait_for(b: &Browser, f: impl Fn(&[PartyInfo]) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f(&b.list()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

#[test]
fn browser_lists_announced_party() {
    let b = Browser::start_on(local(), PARTY_TTL).expect("browser");
    let a = Announcer::start_to(vec![b.local_addr()], announce(7001)).expect("announcer");
    assert!(wait_for(&b, |l| l.len() == 1));
    let p = &b.list()[0];
    assert_eq!(p.ip, IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_eq!(p.tcp_addr().port(), 7001);
    a.update(|x| x.players = 2);
    assert!(wait_for(&b, |l| l.len() == 1 && l[0].announce.players == 2));
}

#[test]
fn party_expires_after_announcer_stops() {
    let b = Browser::start_on(local(), Duration::from_millis(400)).expect("browser");
    let a = Announcer::start_to(vec![b.local_addr()], announce(7002)).expect("announcer");
    assert!(wait_for(&b, |l| l.len() == 1));
    drop(a);
    assert!(wait_for(&b, |l| l.is_empty()));
}

#[test]
fn drop_stops_threads_quickly() {
    let b = Browser::start_on(local(), PARTY_TTL).expect("browser");
    let a = Announcer::start_to(vec![b.local_addr()], announce(7003)).expect("announcer");
    let t = Instant::now();
    drop(a);
    drop(b);
    assert!(t.elapsed() < Duration::from_secs(2));
}
