//! Ignored tests that open the user's reference ROMs (skipped when missing).

use super::*;
use std::io::Read;
use std::path::PathBuf;

const DIR: &str = "C:\\Users\\Usuario\\Desktop\\juegos\\Flash Games\\Emulador\\nens\\emulator-master\\bin\\Games_snes";

fn load(name: &str) -> Option<Vec<u8>> {
    let path = PathBuf::from(DIR).join(name);
    let bytes = std::fs::read(&path).ok()?;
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
fn reference_games_open() {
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
            println!("SKIP {name}: not found");
            continue;
        };
        let c = Cartridge::new(&rom).unwrap_or_else(|e| panic!("{name}: {e}"));
        println!("{name}: {:?}", c.header());
    }
}

#[test]
#[ignore]
fn superfx_games_are_rejected() {
    for name in [
        "Star Fox (USA).zip",
        "Super Mario World 2 - Yoshi's Island (USA).zip",
    ] {
        let Some(rom) = load(name) else {
            println!("SKIP {name}: not found");
            continue;
        };
        let err = Cartridge::new(&rom).err().map(|e| e.to_string());
        println!("{name}: {err:?}");
        assert!(err.is_some_and(|m| m.contains("SuperFX")), "{name}");
    }
}
