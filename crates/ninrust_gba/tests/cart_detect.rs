//! Save-type detection against real ROMs (git-ignored, so every test is `#[ignore]`).
//! Run: `cargo test -p ninrust_gba --test cart_detect -- --ignored --nocapture`.

use ninrust_gba::cart::{Cartridge, SaveKind};

fn check(path: &str, expected: SaveKind) {
    let Ok(bytes) = std::fs::read(path) else {
        println!("SKIP: {path} not found");
        return;
    };
    let cart = Cartridge::new(&bytes).expect("ROM loads");
    println!("{path}: {:?}, title {:?}", cart.save_kind(), cart.title());
    assert_eq!(cart.save_kind(), expected, "{path}");
}

macro_rules! rom_test {
    ($name:ident, $file:literal, $kind:expr) => {
        #[test]
        #[ignore]
        fn $name() {
            check(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../test_roms/gba/", $file),
                $kind,
            );
        }
    };
}

rom_test!(sram_rom, "sram.gba", SaveKind::Sram);
rom_test!(flash64_rom, "flash64.gba", SaveKind::Flash64);
rom_test!(flash128_rom, "flash128.gba", SaveKind::Flash128);
rom_test!(none_rom, "none.gba", SaveKind::None);

const GAMES: &str =
    r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_gba";

#[test]
#[ignore]
fn kirby_is_sram() {
    check(
        &format!("{GAMES}\\Kirby & the Amazing Mirror (USA).gba"),
        SaveKind::Sram,
    );
}

#[test]
#[ignore]
fn metal_slug_is_eeprom() {
    check(
        &format!("{GAMES}\\Metal Slug Advance (Europe).gba"),
        SaveKind::Eeprom,
    );
}
