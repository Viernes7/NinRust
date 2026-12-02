//! Boots the user's HuC1 games. Run with `-- --ignored`.

use ninrust_core::{Button, InputState};
use ninrust_gb::bus::Bus;
use ninrust_gb::cartridge::Cartridge;
use ninrust_gb::cpu::Cpu;

const DIR: &str =
    r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_gb\";
const GAMES: [&str; 2] = [
    "Nectaris GB (Japan) (SGB Enhanced) (En) (1.11).gb",
    "Super B-Daman - Fighting Phoenix (Japan) (SGB Enhanced).gb",
];

fn run(name: &str) {
    let Ok(rom) = std::fs::read(format!("{DIR}{name}")) else {
        println!("Skipping: {name} not found");
        return;
    };
    let cart = Cartridge::new(&rom).expect("valid cartridge");
    let mut bus = Bus::new(cart, 48_000);
    let mut cpu = Cpu::new();
    let mut frames = 0u32;
    while frames < 600 {
        cpu.step(&mut bus);
        if bus.ppu_mut().take_frame_ready() {
            frames += 1;
            let mut input = InputState::new();
            if frames % 60 >= 30 && frames % 60 < 40 {
                input.press(0, Button::Start);
            }
            bus.set_input(&input);
        }
    }
    let frame = bus.ppu().frame();
    let first = frame.pixel(0, 0);
    let varied = (0..144).any(|y| (0..160).any(|x| frame.pixel(x, y) != first));
    assert!(varied, "{name}: frame is a single colour");
}

#[test]
#[ignore]
fn huc1_games_render() {
    for g in GAMES {
        run(g);
    }
}
