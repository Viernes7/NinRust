//! Pixel output, sprite-0 hit, overflow and palette effects.

use super::Ppu;
use super::test_bus::{TestBus, run_dots, run_to, run_to_frame};

const SKY: [u8; 4] = [0x64, 0xB0, 0xFF, 255];
const RED: [u8; 4] = [0xB5, 0x31, 0x20, 255];

/// Tile 1 is solid color 1, tile 2 too (sprites); the whole nametable uses
/// tile 1 when `fill` is true, otherwise only the top-left tile.
fn scene(fill: bool) -> (Ppu, TestBus) {
    let (mut ppu, mut bus) = (Ppu::new(), TestBus::new());
    for tile in 1..=2 {
        bus.mem[tile * 16..tile * 16 + 8].fill(0xFF);
    }
    if fill {
        bus.mem[0x2000..0x23C0].fill(1);
    } else {
        bus.mem[0x2000] = 1;
    }
    ppu.palette[0] = 0x21;
    ppu.palette[1] = 0x16;
    ppu.palette[0x11] = 0x16;
    ppu.oam.fill(0xFF);
    (ppu, bus)
}

/// Runs a frame with rendering on and returns the (scanline, dot) of the
/// first dot at which sprite 0 hit became set.
fn hit_position(ppu: &mut Ppu, bus: &mut TestBus) -> Option<(u16, u16)> {
    run_to_frame(ppu, bus, 1);
    for _ in 0..89342 {
        let pos = (ppu.scanline(), ppu.dot());
        ppu.tick(bus);
        if ppu.sprite0_hit {
            return Some(pos);
        }
    }
    None
}

fn place_sprite_zero(ppu: &mut Ppu, y: u8, x: u8) {
    ppu.oam[..4].copy_from_slice(&[y, 2, 0, x]);
}

#[test]
fn sprite_zero_hit_is_set_at_the_overlap_dot() {
    let (mut ppu, mut bus) = scene(true);
    place_sprite_zero(&mut ppu, 9, 100);
    ppu.cpu_write(0x2001, 0x1E, &mut bus);
    assert_eq!(hit_position(&mut ppu, &mut bus), Some((10, 101)));
    assert_eq!(ppu.cpu_read(0x2002, &mut bus) & 0x40, 0x40);
}

#[test]
fn sprite_zero_hit_is_not_set_at_x_255() {
    let (mut ppu, mut bus) = scene(true);
    place_sprite_zero(&mut ppu, 9, 255);
    ppu.cpu_write(0x2001, 0x1E, &mut bus);
    assert_eq!(hit_position(&mut ppu, &mut bus), None);
}

#[test]
fn sprite_zero_hit_is_not_set_in_a_clipped_left_column() {
    let (mut ppu, mut bus) = scene(true);
    place_sprite_zero(&mut ppu, 9, 0);
    ppu.cpu_write(0x2001, 0x18, &mut bus);
    assert_eq!(hit_position(&mut ppu, &mut bus), None);
    let (mut ppu, mut bus) = scene(true);
    place_sprite_zero(&mut ppu, 9, 0);
    ppu.cpu_write(0x2001, 0x1E, &mut bus);
    assert_eq!(hit_position(&mut ppu, &mut bus), Some((10, 1)));
}

fn overflow_after(sprites: usize) -> bool {
    let (mut ppu, mut bus) = scene(false);
    for i in 0..sprites {
        ppu.oam[i * 4..i * 4 + 4].copy_from_slice(&[9, 2, 0, (i * 8) as u8]);
    }
    ppu.cpu_write(0x2001, 0x1E, &mut bus);
    run_to(&mut ppu, &mut bus, 20, 0);
    ppu.cpu_read(0x2002, &mut bus) & 0x20 != 0
}

#[test]
fn overflow_needs_a_ninth_sprite_on_the_line() {
    assert!(!overflow_after(8));
    assert!(overflow_after(9));
}

#[test]
fn background_tile_renders_expected_pixels() {
    let (mut ppu, mut bus) = scene(false);
    ppu.cpu_write(0x2001, 0x0A, &mut bus);
    run_to_frame(&mut ppu, &mut bus, 2);
    let frame = ppu.frame();
    assert_eq!(frame.pixel(0, 0), Some(RED));
    assert_eq!(frame.pixel(7, 7), Some(RED));
    assert_eq!(frame.pixel(8, 0), Some(SKY));
    assert_eq!(frame.pixel(0, 8), Some(SKY));
    assert_eq!(frame.pixel(255, 239), Some(SKY));
}

#[test]
fn sprite_pixels_are_drawn_over_the_backdrop() {
    let (mut ppu, mut bus) = scene(false);
    ppu.oam[..4].copy_from_slice(&[99, 2, 0, 50]);
    ppu.cpu_write(0x2001, 0x1E, &mut bus);
    run_to_frame(&mut ppu, &mut bus, 2);
    let frame = ppu.frame();
    assert_eq!(frame.pixel(50, 100), Some(RED));
    assert_eq!(frame.pixel(57, 107), Some(RED));
    assert_eq!(frame.pixel(58, 100), Some(SKY));
    assert_eq!(frame.pixel(50, 99), Some(SKY));
}

#[test]
fn grayscale_masks_the_palette_index() {
    let (mut ppu, mut bus) = scene(false);
    ppu.cpu_write(0x2001, 0x0B, &mut bus);
    run_to_frame(&mut ppu, &mut bus, 2);
    assert_eq!(ppu.frame().pixel(0, 0), Some([0xAD, 0xAD, 0xAD, 255]));
    assert_eq!(ppu.frame().pixel(8, 0), Some([0xFF, 0xFE, 0xFF, 255]));
}

#[test]
fn disabled_rendering_shows_backdrop_or_the_palette_under_v() {
    let (mut ppu, mut bus) = scene(false);
    run_dots(&mut ppu, &mut bus, 300);
    assert_eq!(ppu.frame().pixel(0, 0), Some(SKY));
    ppu.cpu_write(0x2006, 0x3F, &mut bus);
    ppu.cpu_write(0x2006, 0x01, &mut bus);
    run_to(&mut ppu, &mut bus, 1, 10);
    assert_eq!(ppu.frame().pixel(3, 1), Some(RED));
}

#[test]
fn emphasis_dims_the_other_channels() {
    let (mut ppu, mut bus) = scene(false);
    ppu.cpu_write(0x2001, 0x20, &mut bus);
    run_dots(&mut ppu, &mut bus, 300);
    // Red emphasis keeps red and dims green and blue to 75 %.
    assert_eq!(ppu.frame().pixel(0, 0), Some([0x64, 0x84, 0xBF, 255]));
}
