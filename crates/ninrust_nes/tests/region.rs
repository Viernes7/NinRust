//! PAL vs NTSC machines: frame rate, frame length in CPU cycles, NMI cadence and
//! save states across regions.

use ninrust_core::{InputState, RomImage, System, SystemKind};
use ninrust_nes::{Nes, Region};

/// Enables NMI and rendering, then spins; the NMI handler counts frames in $00.
fn rom() -> Vec<u8> {
    let mut rom = vec![0u8; 16];
    rom[..4].copy_from_slice(b"NES\x1A");
    rom[4] = 1;
    rom[5] = 1;
    let mut prg = vec![0xEAu8; 0x4000];
    let code = [
        0x78, 0xA2, 0xFF, 0x9A, 0xA9, 0x80, 0x8D, 0x00, 0x20, 0xA9, 0x1E, 0x8D, 0x01, 0x20, 0x4C,
        0x0E, 0x80,
    ];
    prg[..code.len()].copy_from_slice(&code);
    prg[0x20..0x23].copy_from_slice(&[0xE6, 0x00, 0x40]);
    prg[0x3FFA..0x3FFC].copy_from_slice(&0x8020u16.to_le_bytes());
    prg[0x3FFC..0x3FFE].copy_from_slice(&0x8000u16.to_le_bytes());
    rom.extend(prg);
    rom.extend(vec![0x55u8; 0x2000]);
    rom
}

fn machine(region: Region) -> Nes {
    let image = RomImage::new("test.nes", SystemKind::Nes, rom()).unwrap();
    Nes::with_region(&image, region).unwrap()
}

fn run(nes: &mut Nes, frames: usize) {
    let input = InputState::new();
    for _ in 0..frames {
        nes.run_frame(&input);
    }
}

#[test]
fn region_and_frame_rate_are_reported() {
    let pal = machine(Region::Pal);
    assert_eq!(pal.region(), Region::Pal);
    assert!((pal.info().frame_rate - 50.0070).abs() < 0.001);
    let ntsc = machine(Region::Ntsc);
    assert_eq!(ntsc.region(), Region::Ntsc);
    assert!((ntsc.info().frame_rate - 60.0988).abs() < 0.001);
    let default = Nes::new_with_rom_bytes("t.nes", &rom()).unwrap();
    assert_eq!(default.region(), Region::Ntsc, "Nes::new is NTSC");
}

#[test]
fn pal_frame_takes_about_33247_cycles() {
    let mut pal = machine(Region::Pal);
    run(&mut pal, 1);
    let start = pal.bus().cycles();
    run(&mut pal, 100);
    let per_frame = (pal.bus().cycles() - start) as f64 / 100.0;
    assert!((per_frame - 33_247.5).abs() < 2.0, "{per_frame}");
    assert!(pal.bus().ppu().scanline() < 312);
}

#[test]
fn ntsc_frame_takes_about_29780_cycles() {
    let mut ntsc = machine(Region::Ntsc);
    run(&mut ntsc, 1);
    let start = ntsc.bus().cycles();
    run(&mut ntsc, 100);
    let per_frame = (ntsc.bus().cycles() - start) as f64 / 100.0;
    assert!((per_frame - 29_780.5).abs() < 2.0, "{per_frame}");
}

#[test]
fn nmi_runs_once_per_frame_on_pal() {
    let mut pal = machine(Region::Pal);
    run(&mut pal, 50);
    let count = pal.peek(0);
    assert!((48..=50).contains(&count), "NMI count {count}");
}

#[test]
fn pal_runs_are_deterministic_and_round_trip() {
    let (mut a, mut b) = (machine(Region::Pal), machine(Region::Pal));
    run(&mut a, 30);
    run(&mut b, 30);
    assert_eq!(a.save_state(), b.save_state());
    let state = a.save_state();
    run(&mut a, 20);
    let mut c = machine(Region::Pal);
    c.load_state(&state).unwrap();
    run(&mut c, 20);
    assert_eq!(a.save_state(), c.save_state());
    assert_eq!(a.frame().pixels(), c.frame().pixels());
}

#[test]
fn ntsc_state_loads_into_a_pal_machine_and_back() {
    let mut ntsc = machine(Region::Ntsc);
    run(&mut ntsc, 20);
    let ntsc_state = ntsc.save_state();
    let mut pal = machine(Region::Pal);
    pal.load_state(&ntsc_state).unwrap();
    assert_eq!(
        pal.region(),
        Region::Pal,
        "the machine keeps its own region"
    );
    run(&mut pal, 20);
    assert!(pal.peek(0) >= 38);

    let pal_state = pal.save_state();
    let mut ntsc2 = machine(Region::Ntsc);
    ntsc2.load_state(&pal_state).unwrap();
    assert_eq!(ntsc2.region(), Region::Ntsc);
    run(&mut ntsc2, 20);
    assert!(ntsc2.peek(0) >= 38);
}

#[test]
fn ntsc_states_do_not_carry_a_region_trailer() {
    // A PAL state is the NTSC layout plus a 2-byte trailer.
    let (mut ntsc, mut pal) = (machine(Region::Ntsc), machine(Region::Pal));
    assert_eq!(pal.save_state().len(), ntsc.save_state().len() + 2);
    run(&mut ntsc, 3);
    run(&mut pal, 3);
    assert_eq!(pal.save_state().len(), ntsc.save_state().len() + 2);
}

#[test]
fn reset_keeps_the_region() {
    let mut pal = machine(Region::Pal);
    run(&mut pal, 5);
    pal.reset();
    assert_eq!(pal.region(), Region::Pal);
    run(&mut pal, 5);
    assert!(pal.bus().ppu().scanline() < 312);
    pal.soft_reset();
    assert_eq!(pal.region(), Region::Pal);
}
