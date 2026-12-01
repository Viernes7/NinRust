//! Lethal Enforcers II with the mouse-as-Justifier pointer, on both user ROMs
//! (ignored by default; each ROM is skipped when absent).
//!
//! The game is driven to stage 1 of "1PLAYER BLUEGUN" with the gun's Start
//! button, a snapshot is taken, and shots are fired from it at several pointer
//! positions. A hit shows up as the player-1 score (work RAM `0xFFB0A8`, BCD)
//! becoming non-zero. The enemies in the snapshot stand at x 22-65 and x
//! 225-255 (image pixels), so the pointer must score there and only there.

use std::path::Path;

use ninrust_app::rom::load_rom;
use ninrust_core::{Button, InputState, PointerState, System};
use ninrust_md::md::MegaDrive;

const DIR: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)";
const ROMS: [&str; 2] = [
    "Lethal Enforcers II - Gun Fighters (Europe).gen",
    "Lethal Enforcers II - Gun Fighters (USA).zip",
];
/// Player-1 score (BCD word) in the game's work RAM, same in both versions.
const SCORE: usize = 0xB0A8;
/// Frame at which stage 1 is running and the first enemies are on screen.
const STAGE_FRAME: u32 = 1400;

fn pointer(x: u16, y: u16, trigger: bool, start: bool) -> PointerState {
    PointerState {
        x,
        y,
        on_screen: true,
        trigger,
        start,
    }
}

fn run(md: &mut MegaDrive, input: &InputState) {
    let mut audio = Vec::new();
    md.run_frame(input);
    md.drain_audio(&mut audio);
}

/// Boots the ROM and picks "1PLAYER BLUEGUN" with the gun's Start button
/// (right mouse button), the pointer resting off screen.
fn stage_one(name: &str) -> Option<MegaDrive> {
    let loaded = load_rom(&Path::new(DIR).join(name)).ok()?;
    let mut md = MegaDrive::new(&loaded.rom).ok()?;
    assert!(
        md.bus().io.justifier().is_some(),
        "{name}: gun not detected"
    );
    for f in 0..STAGE_FRAME {
        let start =
            ((10..14).contains(&(f % 90)) && f < 400) || ((520..700).contains(&f) && f % 30 < 6);
        let mut input = InputState::new();
        input.set_pointer(PointerState {
            start,
            ..PointerState::default()
        });
        run(&mut md, &input);
    }
    Some(md)
}

fn score(md: &MegaDrive) -> u16 {
    let ram = &md.bus().work_ram;
    u16::from_be_bytes([ram[SCORE], ram[SCORE + 1]])
}

/// Fires at `(x, y)` for 30 frames from `state`; returns the score reached.
fn shoot(md: &mut MegaDrive, state: &[u8], x: u16, y: u16) -> u16 {
    md.load_state(state).expect("state loads");
    for f in 0..30u32 {
        let mut input = InputState::new();
        input.set_pointer(pointer(x, y, f % 6 < 3, false));
        run(md, &input);
    }
    score(md)
}

#[test]
#[ignore]
fn aim_follows_the_pointer_on_both_roms() {
    for name in ROMS {
        let Some(mut md) = stage_one(name) else {
            eprintln!("{name}: ROM missing, skipped");
            continue;
        };
        let state = md.save_state();
        // Both enemies are hit where they are drawn.
        assert!(
            shoot(&mut md, &state, 36, 62) > 0,
            "{name}: left enemy missed"
        );
        assert!(
            shoot(&mut md, &state, 244, 66) > 0,
            "{name}: door enemy missed"
        );
        // Empty places score nothing, among them the spot ~52 px to the right
        // of the left enemy where shots used to land before the calibration.
        for (x, y) in [(100, 62), (150, 200), (36, 200)] {
            assert_eq!(
                shoot(&mut md, &state, x, y),
                0,
                "{name}: ghost hit at {x},{y}"
            );
        }
        println!("{name}: aim follows the pointer");
    }
}

#[test]
#[ignore]
fn latched_hv_tracks_a_moving_pointer_on_both_roms() {
    for name in ROMS {
        let Some(mut md) = stage_one(name) else {
            eprintln!("{name}: ROM missing, skipped");
            continue;
        };
        let mut last_h = 0u16;
        for x in (16..=288u16).step_by(16) {
            // The game alternates blue and pink guns every frame, so a few
            // frames guarantee a blue-gun latch at the new position.
            for _ in 0..4 {
                let mut input = InputState::new();
                input.set_pointer(pointer(x, 100, false, false));
                run(&mut md, &input);
            }
            let hv = md
                .bus()
                .vdp
                .latched_hv()
                .expect("the game enabled the latch");
            assert_eq!(hv >> 8, 100, "{name}: V does not follow y at x={x}");
            let h = hv & 0xFF;
            assert!(
                h > last_h,
                "{name}: H does not grow with x ({x}: {h} <= {last_h})"
            );
            last_h = h;
        }
    }
}

#[test]
#[ignore]
fn pad_and_keyboard_cannot_fire_in_gun_mode_on_both_roms() {
    for name in ROMS {
        let Some(mut md) = stage_one(name) else {
            eprintln!("{name}: ROM missing, skipped");
            continue;
        };
        for f in 0..60u32 {
            let mut input = InputState::new();
            for b in [Button::A, Button::B, Button::C, Button::Right, Button::Down] {
                if f % 6 < 3 {
                    input.press(0, b);
                }
            }
            run(&mut md, &input);
        }
        assert_eq!(score(&md), 0, "{name}: the pad fired in BLUEGUN mode");
    }
}

#[test]
#[ignore]
fn without_a_pointer_nothing_is_hit_on_both_roms() {
    for name in ROMS {
        let Some(mut md) = stage_one(name) else {
            eprintln!("{name}: ROM missing, skipped");
            continue;
        };
        for f in 0..60u32 {
            let mut input = InputState::new();
            input.set_pointer(PointerState {
                trigger: f % 6 < 3,
                ..PointerState::default()
            });
            run(&mut md, &input);
        }
        assert_eq!(score(&md), 0, "{name}: score without aiming");
    }
}
