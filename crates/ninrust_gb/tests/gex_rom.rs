//! Boots Gex - Enter the Gecko (GBC). Run with `-- --ignored`.
//!
//! The game's splash screens (Crave logo, IMS logo, title picture) run a
//! state loop that only accepts the B button and has no timeout, so the
//! game stays on the Crave logo until B is pressed. This test documents that
//! behaviour: without input the state never leaves the Crave logo, and a B
//! press moves the game on to the next splash screen.

use ninrust_core::{Button, InputState};
use ninrust_gb::bus::Bus;
use ninrust_gb::cartridge::Cartridge;
use ninrust_gb::cpu::Cpu;
use ninrust_gb::model::Model;

const PATH: &str = r"C:\Users\Usuario\Desktop\juegos\Flash Games\Emulador\nens\emulator-master\bin\Games_gbc\Gex - Enter the Gecko (USA).gbc";
/// Game state number (WRAM variable) of the splash screen being shown.
const STATE_ADDR: u16 = 0xD6DE;
const STATE_CRAVE_LOGO: u8 = 0x13;
const STATE_IMS_LOGO: u8 = 0x16;

fn run(rom: &[u8], frames: u32, press_b_from: Option<u32>) -> u8 {
    let cart = Cartridge::new(rom).expect("valid cartridge");
    let mut bus = Bus::with_model(cart, 48_000, Model::from_cgb_flag(rom[0x143]));
    let mut cpu = Cpu::for_model(bus.model());
    let mut shown = 0u32;
    while shown < frames {
        cpu.step(&mut bus);
        if bus.ppu_mut().take_frame_ready() {
            shown += 1;
            let mut input = InputState::new();
            if press_b_from.is_some_and(|from| shown >= from && shown < from + 20) {
                input.press(0, Button::B);
            }
            bus.set_input(&input);
        }
    }
    bus.peek(STATE_ADDR)
}

#[test]
#[ignore]
fn gex_waits_on_crave_logo_until_b() {
    let Ok(rom) = std::fs::read(PATH) else {
        println!("Skipping: Gex not found");
        return;
    };
    assert_eq!(run(&rom, 900, None), STATE_CRAVE_LOGO);
    assert_eq!(run(&rom, 900, Some(300)), STATE_IMS_LOGO);
}
