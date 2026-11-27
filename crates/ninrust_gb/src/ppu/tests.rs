//! PPU unit tests.

use ninrust_core::{StateReader, StateWriter};

use super::palette::map_color;
use super::*;

const FRAME_TICKS: u32 = 17_556;

fn ppu() -> Ppu {
    let mut p = Ppu::new();
    p.regs.bgp = 0xE4;
    p.regs.obp0 = 0xE4;
    p.regs.obp1 = 0x1B;
    p
}

fn run_to(p: &mut Ppu, ly: u8, dot: u32) {
    for _ in 0..FRAME_TICKS * 2 {
        if p.ly == ly && p.dot == dot {
            return;
        }
        p.tick();
    }
    panic!("position {ly}:{dot} not reached");
}

fn run_frame(p: &mut Ppu) {
    for _ in 0..FRAME_TICKS {
        p.tick();
    }
}

fn row(p: &mut Ppu, tile_offset: usize, row: usize, lo: u8, hi: u8) {
    p.vram[tile_offset + row * 2] = lo;
    p.vram[tile_offset + row * 2 + 1] = hi;
}

fn shade(p: &Ppu, x: usize, y: usize) -> u8 {
    p.back[y * 160 + x]
}

fn sprite(p: &mut Ppu, n: usize, y: u8, x: u8, tile: u8, flags: u8) {
    p.oam[n * 4..n * 4 + 4].copy_from_slice(&[y, x, tile, flags]);
}

#[test]
fn line_mode_sequence() {
    let mut p = ppu();
    for i in 0..114u32 {
        let expected = match i * 4 {
            0..=79 => Mode::OamScan,
            80..=251 => Mode::Drawing,
            _ => Mode::HBlank,
        };
        assert_eq!(p.mode(), expected, "dot {}", i * 4);
        p.tick();
    }
    assert_eq!((p.ly, p.dot), (1, 0));
}

#[test]
fn frame_has_70224_dots_and_one_vblank() {
    let mut p = ppu();
    let mut vblanks = 0;
    for _ in 0..FRAME_TICKS {
        if p.tick() & interrupts::VBLANK != 0 {
            vblanks += 1;
            assert_eq!(p.ly, 144);
        }
    }
    assert_eq!(vblanks, 1);
    assert_eq!((p.ly, p.dot), (0, 0));
    assert!(p.take_frame_ready());
    assert!(!p.take_frame_ready());
}

#[test]
fn lyc_coincidence_raises_stat_once() {
    let mut p = ppu();
    p.write_register(0xFF45, 5);
    p.write_register(0xFF41, 0x40);
    let mut stats = 0;
    for _ in 0..FRAME_TICKS {
        if p.tick() & interrupts::STAT != 0 {
            stats += 1;
            assert_eq!(p.ly, 5);
            assert_eq!(p.read_register(0xFF41) & 0x04, 0x04);
        }
    }
    assert_eq!(stats, 1);
    assert_eq!(p.read_register(0xFF41) & 0x04, 0);
}

#[test]
fn stat_blocking_merges_overlapping_sources() {
    let mut p = ppu();
    p.write_register(0xFF41, 0x18);
    let mut stats = 0;
    for _ in 0..FRAME_TICKS {
        if p.tick() & interrupts::STAT != 0 {
            stats += 1;
        }
    }
    // 144 H-blanks; the V-blank source continues the line at line 144.
    assert_eq!(stats, 144);
}

#[test]
fn lcd_off_resets_ly_and_blanks_frame() {
    let mut p = ppu();
    run_to(&mut p, 10, 40);
    p.write_register(0xFF40, 0x11);
    assert_eq!(p.read_register(0xFF44), 0);
    assert_eq!(p.read_register(0xFF41) & 3, 0);
    assert!(p.take_frame_ready());
    assert_eq!(p.frame().pixel(5, 5), Some(DMG_SHADES[0]));
    for _ in 0..FRAME_TICKS {
        assert_eq!(p.tick(), 0);
    }
    assert_eq!(p.ly, 0);
    p.write_register(0xFF40, 0x91);
    p.tick();
    assert_eq!(p.dot, 4);
}

#[test]
fn vram_and_oam_blocking_by_mode() {
    let mut p = ppu();
    p.vram[0] = 0x42;
    p.oam[0] = 0x24;
    // Mode 2: OAM blocked, VRAM open.
    assert_eq!(p.read_oam(0xFE00), 0xFF);
    p.write_oam(0xFE00, 1);
    assert_eq!(p.oam[0], 0x24);
    assert_eq!(p.read_vram(0x8000), 0x42);
    p.write_oam_dma(0, 0x33);
    assert_eq!(p.oam[0], 0x33);
    // Mode 3: both blocked.
    run_to(&mut p, 0, 80);
    assert_eq!(p.read_vram(0x8000), 0xFF);
    p.write_vram(0x8000, 9);
    assert_eq!(p.vram[0], 0x42);
    assert_eq!(p.read_oam(0xFE00), 0xFF);
    // Mode 0: both open.
    run_to(&mut p, 0, 252);
    assert_eq!(p.read_vram(0x8000), 0x42);
    assert_eq!(p.read_oam(0xFE00), 0x33);
    p.write_vram(0x8000, 9);
    assert_eq!(p.vram[0], 9);
    // LCD off: everything open.
    p.write_register(0xFF40, 0x11);
    assert_eq!(p.read_oam(0xFE00), 0x33);
}

#[test]
fn background_unsigned_and_signed_tile_addressing() {
    let mut p = ppu();
    p.vram[0x1800] = 1;
    row(&mut p, 16, 0, 0x80, 0);
    run_frame(&mut p);
    assert_eq!((shade(&p, 0, 0), shade(&p, 1, 0)), (1, 0));

    let mut p = ppu();
    p.write_register(0xFF40, 0x81);
    p.vram[0x1800] = 0x80;
    p.vram[0x1801] = 0;
    row(&mut p, 0x800, 0, 0xFF, 0xFF);
    row(&mut p, 0x1000, 0, 0x00, 0xFF);
    run_frame(&mut p);
    assert_eq!(shade(&p, 0, 0), 3);
    assert_eq!(shade(&p, 8, 0), 2);
}

#[test]
fn scx_wraps_around_the_map() {
    let mut p = ppu();
    p.vram[0x1800 + 31] = 1;
    row(&mut p, 16, 0, 0xFF, 0);
    p.regs.scx = 252;
    run_frame(&mut p);
    assert_eq!(shade(&p, 0, 0), 1);
    assert_eq!(shade(&p, 3, 0), 1);
    assert_eq!(shade(&p, 4, 0), 0);
}

#[test]
fn window_uses_its_own_line_counter() {
    let mut p = ppu();
    p.write_register(0xFF40, 0xB9);
    p.regs.wx = 7;
    row(&mut p, 16, 3, 0xFF, 0);
    p.vram[0x1800..0x1800 + 32 * 32].fill(1);
    run_to(&mut p, 2, 100);
    assert_eq!(p.window_line, 3);
    p.regs.lcdc &= !0x20;
    run_to(&mut p, 5, 100);
    assert_eq!(p.window_line, 3);
    assert_eq!(shade(&p, 0, 3), 0);
    p.regs.lcdc |= 0x20;
    run_to(&mut p, 7, 100);
    assert_eq!(shade(&p, 0, 6), 1);
    assert_eq!(shade(&p, 0, 7), 0);
    assert_eq!(p.window_line, 5);
}

#[test]
fn at_most_ten_sprites_per_line() {
    let mut p = ppu();
    p.write_register(0xFF40, 0x93);
    row(&mut p, 32, 0, 0xFF, 0);
    for i in 0..11 {
        sprite(&mut p, i, 16, 8 + 8 * i as u8, 2, 0);
    }
    run_to(&mut p, 0, 100);
    assert_eq!(shade(&p, 72, 0), 1);
    assert_eq!(shade(&p, 80, 0), 0);
}

#[test]
fn sprite_priority_by_x_then_oam_index() {
    let mut p = ppu();
    p.write_register(0xFF40, 0x93);
    row(&mut p, 32, 0, 0xFF, 0);
    sprite(&mut p, 0, 16, 16, 2, 0);
    sprite(&mut p, 1, 16, 12, 2, 0x10);
    run_to(&mut p, 0, 100);
    assert_eq!(shade(&p, 10, 0), 2);
    assert_eq!(shade(&p, 13, 0), 1);

    let mut p = ppu();
    p.write_register(0xFF40, 0x93);
    row(&mut p, 32, 0, 0xFF, 0);
    sprite(&mut p, 0, 16, 16, 2, 0);
    sprite(&mut p, 1, 16, 16, 2, 0x10);
    run_to(&mut p, 0, 100);
    assert_eq!(shade(&p, 8, 0), 1);
}

#[test]
fn sprite_flips() {
    let mut p = ppu();
    p.write_register(0xFF40, 0x93);
    row(&mut p, 48, 0, 0x80, 0);
    row(&mut p, 48, 7, 0xFF, 0);
    sprite(&mut p, 0, 16, 8, 3, 0x20);
    sprite(&mut p, 1, 16, 40, 3, 0x40);
    run_to(&mut p, 0, 100);
    assert_eq!((shade(&p, 0, 0), shade(&p, 7, 0)), (0, 1));
    assert_eq!(shade(&p, 32, 0), 1);
    run_to(&mut p, 7, 100);
    assert_eq!(shade(&p, 32, 7), 1);
}

#[test]
fn tall_sprites_mask_tile_index() {
    let mut p = ppu();
    p.write_register(0xFF40, 0x97);
    row(&mut p, 64, 0, 0xFF, 0);
    row(&mut p, 80, 0, 0x0F, 0);
    sprite(&mut p, 0, 16, 8, 5, 0);
    run_to(&mut p, 8, 100);
    assert_eq!(shade(&p, 0, 0), 1);
    assert_eq!(shade(&p, 7, 0), 1);
    assert_eq!((shade(&p, 0, 8), shade(&p, 4, 8)), (0, 1));
}

#[test]
fn bg_priority_flag_hides_sprite_behind_bg_colors() {
    let mut p = ppu();
    p.write_register(0xFF40, 0x93);
    p.regs.obp0 = 0x1B;
    p.vram[0x1800] = 1;
    row(&mut p, 16, 0, 0x80, 0);
    row(&mut p, 32, 0, 0xFF, 0);
    sprite(&mut p, 0, 16, 8, 2, 0x80);
    run_to(&mut p, 0, 100);
    assert_eq!((shade(&p, 0, 0), shade(&p, 1, 0)), (1, 2));
}

#[test]
fn palette_mapping() {
    assert_eq!(map_color(0x1B, 0), 3);
    assert_eq!(map_color(0x1B, 3), 0);
    let mut p = ppu();
    p.regs.bgp = 0x1B;
    p.vram[0x1800] = 1;
    row(&mut p, 16, 0, 0x80, 0);
    run_to(&mut p, 0, 100);
    assert_eq!((shade(&p, 0, 0), shade(&p, 1, 0)), (2, 3));
}

#[test]
fn save_load_round_trip() {
    let mut p = ppu();
    p.vram[7] = 0x55;
    p.oam[9] = 0x66;
    p.regs.scx = 3;
    p.write_register(0xFF41, 0x48);
    run_to(&mut p, 20, 120);
    let mut w = StateWriter::new();
    p.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut q = Ppu::new();
    q.load_state(&mut StateReader::new(&bytes)).expect("load");
    assert_eq!((q.ly, q.dot), (20, 120));
    assert_eq!((q.vram[7], q.oam[9], q.regs.scx), (0x55, 0x66, 3));
    assert_eq!(q.read_register(0xFF41), p.read_register(0xFF41));
    assert_eq!(q.stat_line, p.stat_line);
    assert_eq!(q.window_line, p.window_line);
}
