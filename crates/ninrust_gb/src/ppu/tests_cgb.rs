//! Game Boy Color PPU tests.

use ninrust_core::{StateReader, StateWriter};

use super::palette::rgb555_to_rgba;
use super::*;
use crate::model::Model;

const FRAME_TICKS: u32 = 17_556;
const WHITE: u16 = 0x7FFF;
const RED: u16 = 0x001F;
const GREEN: u16 = 0x03E0;
const BLUE: u16 = 0x7C00;

fn cgb() -> Ppu {
    let mut p = Ppu::with_model(Model::Cgb);
    p.regs.lcdc = 0x93;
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

fn set_color(ram: &mut [u8], palette: usize, color: usize, rgb: u16) {
    let at = palette * 8 + color * 2;
    ram[at..at + 2].copy_from_slice(&rgb.to_le_bytes());
}

fn px(p: &Ppu, x: usize) -> u16 {
    p.back_cgb[x]
}

/// Tile `n` of bank `bank`: row 0 is `lo`/`hi`.
fn tile_row0(p: &mut Ppu, bank: usize, n: usize, lo: u8, hi: u8) {
    let at = bank * 0x2000 + n * 16;
    p.vram[at] = lo;
    p.vram[at + 1] = hi;
}

fn sprite(p: &mut Ppu, n: usize, x: u8, tile: u8, flags: u8) {
    p.oam[n * 4..n * 4 + 4].copy_from_slice(&[16, x, tile, flags]);
}

/// Background with BG palette 0 colour 1 = red, tile 1 = leftmost pixel set
/// and map (0,0) = tile 1; OBJ palette 0 colour 1 = green, tile 2 solid.
fn scene() -> Ppu {
    let mut p = cgb();
    set_color(&mut p.bg_pal, 0, 1, RED);
    set_color(&mut p.obj_pal, 0, 1, GREEN);
    set_color(&mut p.obj_pal, 1, 1, BLUE);
    tile_row0(&mut p, 0, 1, 0x80, 0);
    tile_row0(&mut p, 0, 2, 0xFF, 0);
    p.vram[0x1800] = 1;
    p
}

fn render(p: &mut Ppu) {
    run_to(p, 0, 100);
}

#[test]
fn vbk_selects_vram_bank() {
    let mut p = cgb();
    assert_eq!(p.read_register(0xFF4F), 0xFE);
    p.write_vram(0x8000, 0x11);
    p.write_register(0xFF4F, 1);
    assert_eq!(p.read_register(0xFF4F), 0xFF);
    assert_eq!(p.read_vram(0x8000), 0);
    p.write_vram(0x8000, 0x22);
    p.write_register(0xFF4F, 0);
    assert_eq!(p.read_vram(0x8000), 0x11);
    assert_eq!((p.vram[0], p.vram[0x2000]), (0x11, 0x22));
}

#[test]
fn dmg_ignores_cgb_registers() {
    let mut p = Ppu::new();
    p.write_register(0xFF4F, 1);
    assert_eq!(p.read_register(0xFF4F), 0xFF);
    assert_eq!(p.read_register(0xFF69), 0xFF);
    p.write_vram(0x8000, 5);
    assert_eq!(p.vram[0], 5);
}

#[test]
fn palette_auto_increment_and_read_back() {
    let mut p = cgb();
    assert_eq!(p.read_register(0xFF68), 0x40);
    p.write_register(0xFF68, 0x80 | 62);
    for v in [1, 2, 3, 4] {
        p.write_register(0xFF69, v);
    }
    assert_eq!(&p.bg_pal[62..], &[1, 2]);
    assert_eq!(&p.bg_pal[..2], &[3, 4]);
    assert_eq!(p.read_register(0xFF68), 0x80 | 0x40 | 2);
    p.write_register(0xFF68, 62);
    assert_eq!(p.read_register(0xFF69), 1);
    assert_eq!(p.read_register(0xFF68), 0x40 | 62);
    p.write_register(0xFF6A, 0x80);
    p.write_register(0xFF6B, 0x77);
    p.write_register(0xFF6A, 0);
    assert_eq!(p.read_register(0xFF6B), 0x77);
    assert_eq!(Ppu::with_model(Model::Cgb).read_register(0xFF69), 0xFF);
}

#[test]
fn mode3_blocks_palette_data_but_still_increments() {
    let mut p = cgb();
    run_to(&mut p, 0, 100);
    p.write_register(0xFF68, 0x80);
    p.write_register(0xFF69, 0x12);
    assert_eq!(p.read_register(0xFF69), 0xFF);
    run_to(&mut p, 0, 300);
    assert_eq!(p.bg_pal[0], 0xFF);
    assert_eq!(p.read_register(0xFF68), 0x80 | 0x40 | 1);
}

#[test]
fn map_attributes_flip_and_select_tile_bank() {
    let mut p = scene();
    p.vram[0x2000 + 0x1800] = 0x20;
    render(&mut p);
    assert_eq!((px(&p, 0), px(&p, 7)), (WHITE, RED));
    let mut p = scene();
    p.vram[0x2000 + 0x1800] = 0x08;
    tile_row0(&mut p, 1, 1, 0x01, 0);
    render(&mut p);
    assert_eq!((px(&p, 0), px(&p, 7)), (WHITE, RED));
    let mut p = scene();
    p.vram[0x2000 + 0x1800] = 0x40;
    tile_row0(&mut p, 0, 1, 0, 0);
    p.vram[16 + 14] = 0x80;
    render(&mut p);
    assert_eq!(px(&p, 0), RED);
}

#[test]
fn map_attribute_palette_selects_bg_palette() {
    let mut p = scene();
    set_color(&mut p.bg_pal, 3, 1, BLUE);
    p.vram[0x2000 + 0x1800] = 3;
    render(&mut p);
    assert_eq!(px(&p, 0), BLUE);
}

#[test]
fn sprite_priority_cases() {
    // Sprite over a non-zero BG pixel.
    let mut p = scene();
    sprite(&mut p, 0, 8, 2, 0);
    render(&mut p);
    assert_eq!(px(&p, 0), GREEN);
    // OAM priority bit: BG wins on colour 1, sprite wins on colour 0.
    let mut p = scene();
    sprite(&mut p, 0, 8, 2, 0x80);
    render(&mut p);
    assert_eq!((px(&p, 0), px(&p, 1)), (RED, GREEN));
    // BG attribute priority bit.
    let mut p = scene();
    p.vram[0x2000 + 0x1800] = 0x80;
    sprite(&mut p, 0, 8, 2, 0);
    render(&mut p);
    assert_eq!((px(&p, 0), px(&p, 1)), (RED, GREEN));
    // Master priority off: sprite always wins and BG is still drawn.
    let mut p = scene();
    p.regs.lcdc = 0x92;
    p.vram[0x2000 + 0x1800] = 0x80;
    sprite(&mut p, 0, 16, 2, 0x80);
    sprite(&mut p, 1, 8, 2, 0x80);
    render(&mut p);
    assert_eq!((px(&p, 0), px(&p, 8)), (GREEN, GREEN));
    let mut p = scene();
    p.regs.lcdc = 0x92;
    render(&mut p);
    assert_eq!(px(&p, 0), RED);
}

#[test]
fn sprite_overlap_prefers_lowest_oam_index() {
    let mut p = scene();
    sprite(&mut p, 0, 12, 2, 0);
    sprite(&mut p, 1, 8, 2, 1);
    render(&mut p);
    assert_eq!((px(&p, 2), px(&p, 5), px(&p, 9)), (BLUE, GREEN, GREEN));
}

#[test]
fn sprite_tile_bank_comes_from_oam_bit_3() {
    let mut p = scene();
    tile_row0(&mut p, 1, 3, 0x80, 0);
    sprite(&mut p, 0, 8, 3, 0x08);
    sprite(&mut p, 1, 40, 3, 0);
    render(&mut p);
    assert_eq!((px(&p, 0), px(&p, 32)), (GREEN, WHITE));
}

#[test]
fn rgb555_expands_channels() {
    assert_eq!(rgb555_to_rgba(0x7FFF), [0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(rgb555_to_rgba(0), [0, 0, 0, 0xFF]);
    assert_eq!(rgb555_to_rgba(RED), [0xFF, 0, 0, 0xFF]);
    assert_eq!(rgb555_to_rgba(0x0010 | (0x08 << 5)), [0x84, 0x42, 0, 0xFF]);
}

#[test]
fn frame_uses_rgb555_and_lcd_off_is_white() {
    let mut p = scene();
    for _ in 0..FRAME_TICKS {
        p.tick();
    }
    assert_eq!(&p.frame().pixels()[..4], &[0xFF, 0, 0, 0xFF]);
    p.write_register(0xFF40, 0x13);
    assert_eq!(&p.frame().pixels()[..4], &[0xFF; 4]);
}

#[test]
fn cgb_state_round_trip() {
    let mut p = cgb();
    p.write_register(0xFF4F, 1);
    p.write_vram(0x8005, 0x99);
    p.write_register(0xFF68, 0x85);
    p.write_register(0xFF69, 0x34);
    p.write_register(0xFF6A, 0x83);
    p.write_register(0xFF6B, 0x56);
    run_to(&mut p, 10, 40);
    let mut w = StateWriter::new();
    p.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut q = Ppu::with_model(Model::Cgb);
    q.load_state(&mut StateReader::new(&bytes)).expect("load");
    assert_eq!((q.vram_bank, q.bcps, q.ocps), (1, 0x86, 0x84));
    assert_eq!(
        (q.vram[0x2005], q.bg_pal[5], q.obj_pal[3]),
        (0x99, 0x34, 0x56)
    );
    assert_eq!((q.ly, q.dot), (10, 40));
}

#[test]
fn dmg_state_length_is_unchanged() {
    let mut w = StateWriter::new();
    Ppu::new().save_state(&mut w);
    assert_eq!(w.into_bytes().len(), 8378);
}

#[test]
fn hblank_entry_fires_once_per_visible_line() {
    let mut p = Ppu::with_model(Model::Cgb);
    let mut count = 0;
    for _ in 0..FRAME_TICKS {
        p.tick();
        if p.take_hblank_entry() {
            count += 1;
        }
    }
    assert_eq!(count, 144);
    assert!(!p.take_hblank_entry());
    let mut d = Ppu::new();
    let n = (0..FRAME_TICKS)
        .filter(|_| {
            d.tick();
            d.take_hblank_entry()
        })
        .count();
    assert_eq!(n, 144);
}
