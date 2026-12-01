//! Ignored tests that run the user's reference ROMs (skipped when missing).

use std::io::Read;
use std::path::PathBuf;

use ninrust_core::{InputState, System};
use ninrust_snes::snes::Snes;
const DIR: &str =
    r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_snes";

fn load(name: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(PathBuf::from(DIR).join(name)).ok()?;
    if !name.ends_with(".zip") {
        return Some(bytes);
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut file = zip.by_index(0).ok()?;
    let mut out = Vec::new();
    file.read_to_end(&mut out).ok()?;
    Some(out)
}

#[test]
#[ignore]
fn reference_games_run_600_frames() {
    let names = [
        "Super Mario World (U) [!].smc",
        "Super Mario Kart (E) [!].smc",
        "F-ZERO (U) [!](el original).smc",
        "Super Star Wars (E) (V1.0) [!].smc",
        "Super Turrican (E) [!].smc",
        "Raiden Trad (U) [!].smc",
        "Pilotwings (USA).zip",
        "Legend of Zelda, The - A Link to the Past (USA).zip",
        "Donkey Kong Country (USA).zip",
        "Chrono Trigger (USA).zip",
        "Super Metroid (Japan, USA) (En,Ja).zip",
        "Mega Man X (USA).zip",
    ];
    for name in names {
        let Some(rom) = load(name) else {
            println!("{name}: missing, skipped");
            continue;
        };
        let mut snes = Snes::from_bytes(&rom).expect("load");
        let mut audio = Vec::new();
        for _ in 0..600 {
            snes.run_frame(&InputState::new());
            audio.clear();
            snes.drain_audio(&mut audio);
        }
        let r = snes.cpu().regs();
        println!(
            "{name}: crc {:08x} pc {:02x}:{:04x}",
            snes.frame().crc32(),
            r.pb,
            r.pc
        );
    }
}

/// CRC32 of the all-black 256x224 frame (forced blank).
const BLACK_FRAME_CRC: u32 = 0xf7e6_ac81;

/// Donkey Kong Country uploads a large SPC driver through the IPL; before the IPL
/// echo fix it never left the black start-up screen. Its intro logos must show.
#[test]
#[ignore]
fn donkey_kong_country_shows_its_intro() {
    let Some(rom) = load("Donkey Kong Country (USA).zip") else {
        println!("Donkey Kong Country: missing, skipped");
        return;
    };
    let mut snes = Snes::from_bytes(&rom).expect("load");
    let mut shown = 0;
    for _ in 0..600 {
        snes.run_frame(&InputState::new());
        if snes.frame().crc32() != BLACK_FRAME_CRC {
            shown += 1;
        }
    }
    assert!(shown > 100, "only {shown} non-black frames in 600");
}
