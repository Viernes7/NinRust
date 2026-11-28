//! System-level tests with tiny synthetic ROMs.

use super::tests_rom::{div_rom, irq_rom, pixel_rom, wait_rom};
use super::{Gba, SAMPLE_RATE};
use ninrust_core::{InputState, RomImage, System, SystemKind};

fn run(g: &mut Gba, frames: usize) {
    let input = InputState::new();
    for _ in 0..frames {
        g.run_frame(&input);
    }
}

fn ewram32(g: &mut Gba, off: u32) -> u32 {
    g.bus_mut().rd32_untimed(0x0200_0000 + off)
}

#[test]
fn rejects_other_systems() {
    let rom = RomImage::new("x", SystemKind::Nes, vec![0; 64]).unwrap();
    assert!(Gba::new(&rom).is_err());
}

#[test]
fn info_is_gba() {
    let g = Gba::from_bytes(&pixel_rom()).unwrap();
    let i = g.info();
    assert_eq!((i.width, i.height, i.sample_rate), (240, 160, SAMPLE_RATE));
    assert_eq!(i.buttons.len(), 10);
}

#[test]
fn mode3_pixel_is_drawn() {
    let mut g = Gba::from_bytes(&pixel_rom()).unwrap();
    run(&mut g, 2);
    assert_eq!(g.frame().pixel(0, 0), Some([255, 0, 0, 255]));
    assert_eq!(g.frame().pixel(1, 0), Some([0, 0, 0, 255]));
}

#[test]
fn vblank_irq_handler_runs_through_the_stub() {
    let mut g = Gba::from_bytes(&irq_rom()).unwrap();
    run(&mut g, 4);
    let n = ewram32(&mut g, 0);
    assert!((3..=5).contains(&n), "handler ran {n} times");
}

#[test]
fn swi_div_is_hle() {
    let mut g = Gba::from_bytes(&div_rom()).unwrap();
    run(&mut g, 1);
    assert_eq!(ewram32(&mut g, 0), 3);
    assert_eq!(ewram32(&mut g, 4), 1);
}

#[test]
fn vblank_intr_wait_returns_once_per_frame() {
    let mut g = Gba::from_bytes(&wait_rom()).unwrap();
    run(&mut g, 6);
    let n = ewram32(&mut g, 0);
    assert!((4..=6).contains(&n), "returned {n} times");
}

#[test]
fn keys_reach_keyinput() {
    let mut g = Gba::from_bytes(&pixel_rom()).unwrap();
    let mut input = InputState::new();
    input.press(0, ninrust_core::Button::Start);
    input.press(0, ninrust_core::Button::L);
    g.run_frame(&input);
    let v = g.bus_mut().rd16_untimed(0x0400_0130);
    assert_eq!(v, 0x3FF & !(1 << 3) & !(1 << 9));
}

#[test]
fn save_state_round_trip() {
    let mut g = Gba::from_bytes(&wait_rom()).unwrap();
    run(&mut g, 30);
    let state = g.save_state();
    run(&mut g, 10);
    let want = (g.frame().crc32(), ewram32(&mut g, 0));
    g.load_state(&state).unwrap();
    run(&mut g, 10);
    assert_eq!((g.frame().crc32(), ewram32(&mut g, 0)), want);
    assert!(g.load_state(&state[..10]).is_err());
}

#[test]
fn reset_restarts() {
    let mut g = Gba::from_bytes(&wait_rom()).unwrap();
    run(&mut g, 5);
    g.reset();
    assert_eq!(g.cpu().pc(), 0x0800_0000);
    run(&mut g, 2);
    let mut out = Vec::new();
    g.drain_audio(&mut out);
    assert!(g.battery_ram().is_none());
}
