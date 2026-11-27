//! PAL (2C07) timing: 312 scanlines, no odd-frame skip, swapped emphasis bits.

use super::palette::rgba;
use super::test_bus::{TestBus, run_to};
use super::{Ppu, SCREEN_HEIGHT};
use crate::region::Region;

fn pal() -> (Ppu, TestBus) {
    (Ppu::with_region(Region::Pal), TestBus::new())
}

fn frame_len(ppu: &mut Ppu, bus: &mut TestBus) -> usize {
    let start = ppu.frame_count();
    let mut n = 0;
    while ppu.frame_count() == start {
        ppu.tick(bus);
        n += 1;
    }
    n
}

#[test]
fn pal_frame_is_312_lines_without_rendering() {
    let (mut ppu, mut bus) = pal();
    for _ in 0..3 {
        assert_eq!(frame_len(&mut ppu, &mut bus), 312 * 341);
    }
}

#[test]
fn pal_has_no_odd_frame_dot_skip() {
    let (mut ppu, mut bus) = pal();
    ppu.cpu_write(0x2001, 0x08, &mut bus);
    for _ in 0..4 {
        assert_eq!(frame_len(&mut ppu, &mut bus), 312 * 341);
    }
}

#[test]
fn ntsc_still_skips_a_dot() {
    let (mut ppu, mut bus) = (Ppu::with_region(Region::Ntsc), TestBus::new());
    ppu.cpu_write(0x2001, 0x08, &mut bus);
    assert_eq!(frame_len(&mut ppu, &mut bus), 262 * 341);
    assert_eq!(frame_len(&mut ppu, &mut bus), 262 * 341 - 1);
}

#[test]
fn pal_vblank_is_set_at_241_1_and_cleared_at_311_1() {
    let (mut ppu, mut bus) = pal();
    ppu.cpu_write(0x2000, 0x80, &mut bus);
    run_to(&mut ppu, &mut bus, 241, 1);
    assert!(!ppu.nmi_line());
    ppu.tick(&mut bus);
    assert!(ppu.nmi_line(), "NMI line rises at 241/1");
    assert!(ppu.take_frame_ready());
    // Still in VBlank where the NTSC pre-render line would have cleared it.
    run_to(&mut ppu, &mut bus, 261, 2);
    assert!(ppu.nmi_line());
    run_to(&mut ppu, &mut bus, 311, 1);
    assert!(ppu.nmi_line());
    ppu.tick(&mut bus);
    assert!(!ppu.nmi_line(), "cleared on the pre-render line (311)");
    run_to(&mut ppu, &mut bus, 0, 0);
    assert_eq!(ppu.scanline(), 0);
}

#[test]
fn pal_pre_render_line_is_the_last_one() {
    let (mut ppu, mut bus) = pal();
    // Pre-render fetches set v from t at dots 280-304 of line 311 only.
    ppu.cpu_write(0x2001, 0x08, &mut bus);
    run_to(&mut ppu, &mut bus, 311, 0);
    assert_eq!(ppu.scanline(), 311);
    assert_eq!(SCREEN_HEIGHT, 240);
}

#[test]
fn emphasis_red_and_green_swap_on_pal() {
    // Index 0x20 is white-ish; emphasizing red dims green and blue.
    let ntsc_red = rgba(0x20, 0x20, false);
    let pal_bit5 = rgba(0x20, 0x20, true);
    let ntsc_green = rgba(0x20, 0x40, false);
    let pal_bit6 = rgba(0x20, 0x40, true);
    assert_eq!(pal_bit5, ntsc_green);
    assert_eq!(pal_bit6, ntsc_red);
    assert_eq!(
        rgba(0x20, 0x80, false),
        rgba(0x20, 0x80, true),
        "blue unchanged"
    );
    assert_eq!(rgba(0x20, 0, false), rgba(0x20, 0, true));
}

#[test]
fn ppu_state_clamps_scanline_to_region() {
    let (mut ppu, mut bus) = pal();
    run_to(&mut ppu, &mut bus, 300, 5);
    let mut w = ninrust_core::StateWriter::new();
    ppu.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut pal_copy = Ppu::with_region(Region::Pal);
    pal_copy
        .load_state(&mut ninrust_core::StateReader::new(&bytes))
        .unwrap();
    assert_eq!((pal_copy.scanline(), pal_copy.dot()), (300, 5));
    let mut ntsc_copy = Ppu::new();
    ntsc_copy
        .load_state(&mut ninrust_core::StateReader::new(&bytes))
        .unwrap();
    assert_eq!(ntsc_copy.scanline(), 261);
}
