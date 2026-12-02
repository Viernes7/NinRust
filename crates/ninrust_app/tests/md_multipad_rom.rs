//! Mega Bomberman with the EA 4-Way Play (ignored by default; skipped when the
//! ROM is absent). The game detects the adapter at boot; in battle mode with
//! four combatants, pads 3 and 4 must drive their own cursors. The zip is read
//! in memory only: nothing from it is ever written to disk.

use std::path::Path;

use ninrust_app::rom::load_rom;
use ninrust_core::{Button, InputState, System};
use ninrust_md::io::AdapterKind;
use ninrust_md::md::MegaDrive;

const ZIP: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)\Mega Bomberman (USA).zip";

fn hold(md: &mut MegaDrive, frames: u32, who: &[(usize, Button)]) {
    for _ in 0..frames {
        let mut i = InputState::new();
        for (p, b) in who {
            i.press(*p, *b);
        }
        md.run_frame(&i);
    }
}

fn tap(md: &mut MegaDrive, who: &[(usize, Button)], settle: u32) {
    hold(md, 3, who);
    hold(md, settle, &[]);
}

/// Boots into a four-player battle.
fn boot_to_battle() -> Option<MegaDrive> {
    if !Path::new(ZIP).exists() {
        return None;
    }
    let loaded = load_rom(Path::new(ZIP)).expect("rom loads");
    let mut md = MegaDrive::new(&loaded.rom).expect("md core builds");
    hold(&mut md, 3300, &[]); // intro and title
    tap(&mut md, &[(0, Button::Down)], 30); // battle game
    tap(&mut md, &[(0, Button::Start)], 120);
    tap(&mut md, &[(0, Button::Start)], 120);
    for _ in 0..3 {
        tap(&mut md, &[(0, Button::Down)], 60); // 4 combatants
    }
    for _ in 0..3 {
        tap(&mut md, &[(0, Button::Start)], 200); // games, select, stage
    }
    tap(&mut md, &[(0, Button::Start)], 600); // battle starts
    Some(md)
}

#[test]
#[ignore = "needs the user's ROMs"]
fn mega_bomberman_registers_players_three_and_four() {
    let Some(mut md) = boot_to_battle() else {
        eprintln!("skipped: ROM missing");
        return;
    };
    assert_eq!(md.players(), 4);
    assert_eq!(
        md.bus().io.multipad().map(|m| m.kind()),
        Some(AdapterKind::FourWayPlay)
    );
    let snap = md.save_state();
    let mut result = |who: &[(usize, Button)]| {
        md.load_state(&snap).expect("state loads");
        hold(&mut md, 40, who);
        md.frame().crc32()
    };
    let idle = result(&[]);
    let mut outcomes = Vec::new();
    for player in 0..4 {
        let crcs: Vec<u32> = [Button::Up, Button::Down, Button::Left, Button::Right]
            .iter()
            .map(|b| result(&[(player, *b)]))
            .collect();
        assert!(
            crcs.iter().any(|c| *c != idle),
            "player {} input ignored",
            player + 1
        );
        outcomes.push(crcs);
    }
    // Each player drives a different character, so the pictures differ.
    for a in 0..4 {
        for b in (a + 1)..4 {
            assert_ne!(outcomes[a], outcomes[b], "players {a} and {b} look alike");
        }
    }
}
