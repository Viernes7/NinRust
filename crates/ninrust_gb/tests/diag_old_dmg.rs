//! Early MBC1 DMG games that start with `EI; HALT` and an interrupt already
//! pending. They need HALT to return to the HALT opcode after the handler.
//! Run with `-- --ignored`; skipped when the ROMs are missing.

use ninrust_core::{InputState, System};
use ninrust_gb::GameBoy;

const DIR: &str =
    "C:/Users/Usuario/Desktop/juegos/Flash Games/Emulador/nens/emulator-master/bin/Games_gb/";

const GAMES: [&str; 6] = [
    "Quarth (USA).gb",
    "Tail 'Gator (USA).gb",
    "Amazing Penguin (USA).gb",
    "Battleship - The Classic Naval Combat Game (USA).gb",
    "Road Rash (USA).gb",
    "Momotarou Dengeki (Japan) (En) (0.91).gb",
];

fn distinct_pixels(gb: &GameBoy) -> usize {
    let mut seen = Vec::new();
    for y in 0..144 {
        for x in 0..160 {
            let px = gb.frame().pixel(x, y);
            if !seen.contains(&px) {
                seen.push(px);
            }
        }
    }
    seen.len()
}

#[test]
#[ignore]
fn old_dmg_games_leave_blank_screen() {
    for name in GAMES {
        let Ok(rom) = std::fs::read(format!("{DIR}{name}")) else {
            println!("Skipping: {name} not found");
            continue;
        };
        let mut gb = GameBoy::new_with_rom_bytes(name, &rom).expect("valid rom");
        let input = InputState::new();
        let mut best = 0;
        for frame in 0..900 {
            gb.run_frame(&input);
            if frame % 30 == 0 {
                best = best.max(distinct_pixels(&gb));
            }
        }
        assert!(best > 1, "{name} never left the blank screen");
    }
}
