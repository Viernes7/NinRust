//! Creates emulation cores from loaded ROMs.

use ninrust_core::{System, SystemKind, TestPatternSystem};
use ninrust_gb::GameBoy;
use ninrust_gba::Gba;
use ninrust_md::MegaDrive;
use ninrust_nes::{Nes, Region};
use ninrust_snes::Snes;

use crate::config::RegionChoice;
use crate::error::AppResult;
use crate::rom::LoadedRom;
use crate::rom::region::{self, RegionInfo};

/// Video region a NES ROM runs with, given the user's setting; `None` for
/// other systems.
pub fn region_info(rom: &LoadedRom, choice: RegionChoice) -> Option<RegionInfo> {
    if rom.rom.kind() != SystemKind::Nes {
        return None;
    }
    let source_stem = rom.source.file_stem().map(|s| s.to_string_lossy());
    let source_name = rom.source.file_name().map(|s| s.to_string_lossy());
    let names: Vec<&str> = [
        Some(rom.rom.name()),
        source_stem.as_deref(),
        source_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    let detected = region::detect(rom.rom.data(), rom.rom.crc32(), &names);
    Some(region::resolve(choice, detected))
}

/// Builds the emulation core for `rom` with automatic region detection.
pub fn create_system(rom: &LoadedRom) -> AppResult<Box<dyn System>> {
    create_system_with(rom, RegionChoice::Auto)
}

/// Builds the emulation core for `rom`; for NES games `choice` is the user's
/// region setting applied on top of automatic detection.
///
/// Extension point: each new core gets its own arm in the `match` below;
/// unsupported cartridges surface the core's error.
pub fn create_system_with(rom: &LoadedRom, choice: RegionChoice) -> AppResult<Box<dyn System>> {
    match rom.rom.kind() {
        SystemKind::GameBoy | SystemKind::GameBoyColor => Ok(Box::new(GameBoy::new(&rom.rom)?)),
        SystemKind::Nes => {
            let region = region_info(rom, choice).map_or(Region::Ntsc, |i| i.active);
            Ok(Box::new(Nes::with_region(&rom.rom, region)?))
        }
        SystemKind::GameBoyAdvance => Ok(Box::new(Gba::new(&rom.rom)?)),
        SystemKind::MegaDrive => Ok(Box::new(MegaDrive::new(&rom.rom)?)),
        SystemKind::Snes => Ok(Box::new(Snes::new(&rom.rom)?)),
    }
}

/// Returns the built-in test pattern system.
pub fn test_pattern() -> Box<dyn System> {
    Box::new(TestPatternSystem::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::load_rom_from_bytes;

    #[test]
    fn nes_rom_creates_a_core() {
        let mut bytes = vec![b'N', b'E', b'S', 0x1A, 1, 1, 0, 0];
        bytes.resize(16, 0);
        bytes.resize(16 + 16 * 1024 + 8 * 1024, 0);
        let rom = load_rom_from_bytes("test.nes", bytes).expect("synthetic rom loads");
        let system = create_system(&rom).expect("nes core");
        let info = system.info();
        assert_eq!(info.kind, SystemKind::Nes);
        assert_eq!((info.width, info.height), (256, 240));
    }

    fn nes_bytes(b9: u8) -> Vec<u8> {
        let mut bytes = vec![b'N', b'E', b'S', 0x1A, 1, 1, 0, 0, 0, b9];
        bytes.resize(16, 0);
        bytes.resize(16 + 16 * 1024 + 8 * 1024, 0);
        bytes
    }

    #[test]
    fn nes_region_follows_detection_and_override() {
        let plain = load_rom_from_bytes("Game.nes", nes_bytes(0)).unwrap();
        let tagged = load_rom_from_bytes("Golf (E) [!].nes", nes_bytes(0)).unwrap();
        let header_pal = load_rom_from_bytes("Game.nes", nes_bytes(1)).unwrap();
        let rate =
            |rom: &LoadedRom, choice| create_system_with(rom, choice).unwrap().info().frame_rate;
        assert!((rate(&plain, RegionChoice::Auto) - 60.0988).abs() < 0.001);
        assert!((rate(&tagged, RegionChoice::Auto) - 50.0070).abs() < 0.001);
        assert!((rate(&header_pal, RegionChoice::Auto) - 50.0070).abs() < 0.001);
        assert!((rate(&plain, RegionChoice::Pal) - 50.0070).abs() < 0.001);
        assert!((rate(&tagged, RegionChoice::Ntsc) - 60.0988).abs() < 0.001);
        assert_eq!(
            region_info(&tagged, RegionChoice::Pal).unwrap().active,
            Region::Pal
        );
    }

    #[test]
    fn region_info_is_none_outside_the_nes() {
        let gb =
            load_rom_from_bytes("a (E).gb", crate::rom::header_gb::tests::synthetic(0)).unwrap();
        assert!(region_info(&gb, RegionChoice::Pal).is_none());
    }

    #[test]
    fn gba_rom_creates_a_core() {
        let bytes = crate::rom::header_gba::tests::synthetic();
        let rom = load_rom_from_bytes("test.gba", bytes).expect("synthetic rom loads");
        let system = create_system(&rom).expect("gba core");
        let info = system.info();
        assert_eq!(info.kind, SystemKind::GameBoyAdvance);
        assert_eq!((info.width, info.height), (240, 160));
    }

    #[test]
    fn mega_drive_rom_creates_a_core() {
        let bytes = crate::rom::header_md::tests::synthetic();
        let rom = load_rom_from_bytes("test.md", bytes).expect("synthetic rom loads");
        let system = create_system(&rom).expect("mega drive core");
        let info = system.info();
        assert_eq!(info.kind, SystemKind::MegaDrive);
        assert_eq!((info.width, info.height), (320, 224));
    }

    /// Detects and builds a core for every user-supplied `.gen` ROM.
    #[test]
    #[ignore = "needs the user's ROM folder"]
    fn user_mega_drive_roms_are_detected() {
        let dir = std::path::Path::new(
            r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\sega (genesis.gen)",
        );
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut count = 0;
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|e| e != "gen") {
                continue;
            }
            let rom = crate::rom::load_rom(&path).expect("rom loads");
            assert_eq!(rom.rom.kind(), SystemKind::MegaDrive, "{path:?}");
            assert!(create_system(&rom).is_ok(), "{path:?}");
            count += 1;
        }
        println!("detected {count} Mega Drive ROMs");
    }

    #[test]
    fn snes_rom_creates_a_core() {
        let bytes = crate::rom::header_snes::tests::synthetic();
        let rom = load_rom_from_bytes("test.smc", bytes).expect("synthetic rom loads");
        let system = create_system(&rom).expect("snes core");
        let info = system.info();
        assert_eq!(info.kind, SystemKind::Snes);
        assert_eq!((info.width, info.height), (256, 224));
    }

    #[test]
    fn snes_unsupported_coprocessor_reports_the_core_error() {
        let mut bytes = crate::rom::header_snes::tests::synthetic();
        bytes[0x7FC0 + 0x16] = 0x13; // SuperFX
        let rom = load_rom_from_bytes("fx.smc", bytes).expect("synthetic rom loads");
        let Err(err) = create_system(&rom) else {
            panic!("SuperFX must be rejected");
        };
        let text = err.to_string();
        println!("error: {text}");
        assert!(text.to_lowercase().contains("superfx"), "{text}");
    }

    /// Detects and builds a core for every user-supplied `.smc` ROM.
    #[test]
    #[ignore = "needs the user's ROM folder"]
    fn user_snes_roms_are_detected() {
        let dir = std::path::Path::new(
            r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_snes",
        );
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut count = 0;
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|e| e != "smc") {
                continue;
            }
            let rom = crate::rom::load_rom(&path).expect("rom loads");
            assert_eq!(rom.rom.kind(), SystemKind::Snes, "{path:?}");
            println!("{path:?}: core ok = {}", create_system(&rom).is_ok());
            count += 1;
        }
        println!("detected {count} SNES ROMs");
    }

    #[test]
    fn game_boy_rom_creates_a_core() {
        let bytes = crate::rom::header_gb::tests::synthetic(0);
        let rom = load_rom_from_bytes("test.gb", bytes).expect("synthetic rom loads");
        let system = create_system(&rom).expect("game boy core");
        assert_eq!(system.info().kind, SystemKind::GameBoy);
    }

    #[test]
    fn test_pattern_is_available() {
        assert_eq!(test_pattern().info().width, 160);
    }
}
