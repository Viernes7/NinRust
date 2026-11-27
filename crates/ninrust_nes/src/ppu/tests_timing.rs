//! Frame timing, VBlank, NMI and the $2002 race.

use super::Ppu;
use super::test_bus::{TestBus, run_dots, run_to, run_to_frame};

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
fn frame_has_89342_dots_with_rendering_disabled() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    for _ in 0..3 {
        assert_eq!(frame_len(&mut ppu, &mut bus), 89342);
    }
}

#[test]
fn odd_frames_skip_one_dot_with_rendering_enabled() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    ppu.cpu_write(0x2001, 0x08, &mut bus);
    assert_eq!(frame_len(&mut ppu, &mut bus), 89342);
    assert_eq!(frame_len(&mut ppu, &mut bus), 89341);
    assert_eq!(frame_len(&mut ppu, &mut bus), 89342);
    assert_eq!(frame_len(&mut ppu, &mut bus), 89341);
}

#[test]
fn vblank_is_set_at_241_1_and_cleared_at_261_1() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    ppu.cpu_write(0x2000, 0x80, &mut bus);
    run_to(&mut ppu, &mut bus, 241, 1);
    assert!(!ppu.nmi_line());
    assert!(!ppu.take_frame_ready());
    ppu.tick(&mut bus);
    assert!(ppu.nmi_line());
    assert!(ppu.take_frame_ready());
    assert!(!ppu.take_frame_ready());
    run_to(&mut ppu, &mut bus, 261, 1);
    assert!(ppu.nmi_line());
    ppu.tick(&mut bus);
    assert!(!ppu.nmi_line());
}

#[test]
fn nmi_line_follows_ctrl_bit_7() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    run_to(&mut ppu, &mut bus, 245, 0);
    assert!(!ppu.nmi_line());
    ppu.cpu_write(0x2000, 0x80, &mut bus);
    assert!(ppu.nmi_line());
    ppu.cpu_write(0x2000, 0x00, &mut bus);
    assert!(!ppu.nmi_line());
}

#[test]
fn status_read_clears_vblank_and_write_toggle() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    run_to(&mut ppu, &mut bus, 250, 0);
    ppu.cpu_write(0x2006, 0x3F, &mut bus);
    assert!(ppu.w);
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x80, 0x80);
    assert!(!ppu.w);
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x80, 0);
}

#[test]
fn status_read_on_the_vblank_dot_suppresses_the_flag() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    ppu.cpu_write(0x2000, 0x80, &mut bus);
    // The read lands on the PPU clock that sets the flag (next dot is 1).
    run_to(&mut ppu, &mut bus, 241, 1);
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x80, 0);
    run_dots(&mut ppu, &mut bus, 3);
    assert!(!ppu.nmi_line());
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x80, 0);
    // The frame still completes and the next frame is normal.
    assert!(ppu.take_frame_ready());
    run_to(&mut ppu, &mut bus, 242, 0);
    run_to(&mut ppu, &mut bus, 241, 2);
    assert!(ppu.nmi_line());
}

#[test]
fn status_read_one_dot_before_the_vblank_dot_does_not_suppress() {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    run_to(&mut ppu, &mut bus, 241, 0);
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x80, 0);
    run_dots(&mut ppu, &mut bus, 2);
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x80, 0x80);
}

#[test]
fn odd_frame_skip_uses_rendering_state_from_one_dot_earlier() {
    // Dots left in the pre-render line of an odd frame after enabling
    // rendering just before `enable_at_dot` is processed.
    let dots_left = |enable_at_dot: u16| {
        let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
        run_to_frame(&mut ppu, &mut bus, 1);
        run_to(&mut ppu, &mut bus, 261, enable_at_dot);
        ppu.cpu_write(0x2001, 0x08, &mut bus);
        let start = ppu.frame_count();
        let mut n = 0;
        while ppu.frame_count() == start {
            ppu.tick(&mut bus);
            n += 1;
        }
        n
    };
    // Enabled before dot 338 is processed: dot 340 is skipped (338, 339).
    assert_eq!(dots_left(338), 2);
    // Enabled one dot later: too late to skip (339, 340).
    assert_eq!(dots_left(339), 2);
    // Enabled earlier still: skipped as well.
    assert_eq!(dots_left(300), 40);
}
