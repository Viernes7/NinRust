//! Creates emulation cores from loaded ROMs.

use ninrust_core::{System, SystemKind, TestPatternSystem};
use ninrust_gb::GameBoy;

use crate::error::{AppError, AppResult};
use crate::rom::LoadedRom;

/// Builds the emulation core for `rom`.
///
/// Extension point: each new core gets its own arm in the `match` below;
/// systems without a core report `CoreUnavailable`.
pub fn create_system(rom: &LoadedRom) -> AppResult<Box<dyn System>> {
    match rom.rom.kind() {
        SystemKind::GameBoy | SystemKind::GameBoyColor => Ok(Box::new(GameBoy::new(&rom.rom)?)),
        SystemKind::Nes | SystemKind::GameBoyAdvance | SystemKind::MegaDrive | SystemKind::Snes => {
            Err(AppError::CoreUnavailable(
                rom.rom.kind().display_name().to_string(),
            ))
        }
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
    fn nes_rom_has_no_core_yet() {
        let mut bytes = vec![b'N', b'E', b'S', 0x1A, 1, 0, 0, 0];
        bytes.resize(16, 0);
        bytes.resize(16 + 16 * 1024, 0);
        let rom = load_rom_from_bytes("test.nes", bytes).expect("synthetic rom loads");
        match create_system(&rom) {
            Err(AppError::CoreUnavailable(name)) => assert_eq!(name, "NES"),
            other => panic!("unexpected result: {:?}", other.map(|_| ())),
        }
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
