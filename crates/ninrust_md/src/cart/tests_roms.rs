//! Header checks against the user's ROM collection (ignored by default).

use super::*;
use std::path::PathBuf;

fn load(name: &str) -> Option<Cartridge> {
    let dir = PathBuf::from(
        r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)",
    );
    let data = std::fs::read(dir.join(name)).ok()?;
    Some(Cartridge::new(&data).unwrap_or_else(|e| panic!("{name}: {e}")))
}

const ROMS: [&str; 9] = [
    "Bio Hazard Battle (USA, Europe).gen",
    "Castlevania - The New Generation (Europe).gen",
    "Contra - Hard Corps (USA, Korea).gen",
    "Duke Nukem 3D (Brazil).gen",
    "Gynoug (Europe).gen",
    "Lethal Enforcers II - Gun Fighters (Europe).gen",
    "Pirates! Gold (USA).gen",
    "Sunset Riders (USA).gen",
    "Tom Mason's Dinosaurs for Hire (USA).gen",
];

#[test]
#[ignore]
fn user_rom_headers() {
    for name in ROMS {
        let Some(c) = load(name) else {
            eprintln!("skipping missing ROM {name}");
            continue;
        };
        let h = c.header();
        let r = c.region_codes();
        eprintln!(
            "{name}: {:?} io={:?} regions={r:?} ram={:?}",
            h.overseas_title, h.io_support, h.ram
        );
        if name.starts_with("Contra") || name.starts_with("Duke") {
            assert!(h.supports_six_button(), "{name} six-button");
        }
        if name.starts_with("Pirates") || name.starts_with("Duke") {
            assert!(h.has_battery(), "{name} battery");
            assert!(c.battery_ram().is_some(), "{name} sram");
        }
        if name.starts_with("Castlevania")
            || name.starts_with("Gynoug")
            || name.starts_with("Lethal")
        {
            assert!(r.europe && !r.japan && !r.usa, "{name} Europe only");
        }
    }
}
