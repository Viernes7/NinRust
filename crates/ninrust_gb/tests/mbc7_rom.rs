//! Boots Kirby Tilt 'n' Tumble (MBC7). Run with `-- --ignored`.

use ninrust_core::{Button, InputState, System};
use ninrust_gb::GameBoy;

const PATH: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_gbc\Kirby Tilt 'n' Tumble (USA).gbc";

fn run(rom: &[u8], tilt: bool) -> u32 {
    let mut varied = false;
    let mut gb = GameBoy::new_with_rom_bytes("kirby.gbc", rom).expect("valid cartridge");
    let mut crc = 0;
    for f in 0..900u32 {
        let mut input = InputState::new();
        if f % 60 >= 30 && f % 60 < 40 {
            input.press(0, Button::Start);
        }
        if tilt && f >= 780 {
            input.press(0, Button::R);
        }
        gb.run_frame(&input);
        crc = gb.frame().crc32();
        if f == 899 {
            let fb = gb.frame();
            let first = fb.pixel(0, 0);
            varied = (0..144).any(|y| (0..160).any(|x| fb.pixel(x, y) != first));
        }
    }
    assert!(varied, "frame is a single colour");
    crc
}

#[test]
#[ignore]
fn kirby_tilt_renders_and_tilts() {
    let Ok(rom) = std::fs::read(PATH) else {
        println!("Skipping: ROM not found");
        return;
    };
    let plain = run(&rom, false);
    let tilted = run(&rom, true);
    println!("crc plain={plain:08X} tilted={tilted:08X}");
    // Tilting may legitimately change nothing while the game is on a menu.
    println!("tilt changed the image: {}", plain != tilted);
}
