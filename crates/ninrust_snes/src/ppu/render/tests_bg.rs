use super::render_layers;
use crate::ppu::layers::LineLayers;
use crate::ppu::{PpuMemory, PpuRegs};

fn word(p0: u8, p1: u8) -> u16 {
    u16::from(p0) | (u16::from(p1) << 8)
}

fn run(regs: &PpuRegs, mem: &PpuMemory, line: u16) -> Box<LineLayers> {
    let mut out = Box::new(LineLayers::new());
    render_layers(regs, mem, line, &mut out);
    out
}

fn setup(mode: u8) -> (PpuRegs, PpuMemory) {
    let r = PpuRegs {
        bgmode: mode,
        bgnba: [1, 0], // BG1 characters at word 0x1000
        ..PpuRegs::default()
    };
    (r, PpuMemory::new())
}

#[test]
fn mode0_2bpp_with_palette() {
    let (r, mut m) = setup(0);
    m.vram[0] = 1 | (1 << 10); // tile 1, palette 1
    m.vram[0x1000 + 8 + 1] = word(0xAA, 0);
    m.cgram[5] = 0x1234;
    let o = run(&r, &m, 1);
    assert!(o.bg[0][0].opaque && o.bg[0][0].color == 0x1234);
    assert!(!o.bg[0][1].opaque && o.bg[0][2].opaque);
}

#[test]
fn mode1_4bpp() {
    let (r, mut m) = setup(1);
    m.vram[0] = 1 | (2 << 10);
    m.vram[0x1000 + 16 + 1] = word(0x80, 0);
    m.vram[0x1000 + 16 + 1 + 8] = word(0x80, 0);
    m.cgram[2 * 16 + 5] = 0x4321;
    let o = run(&r, &m, 1);
    assert_eq!(o.bg[0][0].color, 0x4321);
}

#[test]
fn flips() {
    let (r, mut m) = setup(0);
    m.vram[0] = 1 | 0x4000;
    m.vram[0x1000 + 9] = word(0x80, 0);
    m.cgram[1] = 7;
    let o = run(&r, &m, 1);
    assert!(o.bg[0][7].opaque && !o.bg[0][0].opaque);
    m.vram[0] = 1 | 0x8000; // vflip: row 1 shows source row 6
    m.vram[0x1000 + 8 + 6] = word(0x80, 0);
    m.vram[0x1000 + 9] = 0;
    let o = run(&r, &m, 1);
    assert!(o.bg[0][0].opaque);
}

#[test]
fn tile16() {
    let (mut r, mut m) = setup(0);
    r.bgmode |= 0x10;
    m.vram[0] = 0;
    m.vram[0x1000 + 8 + 1] = word(0x80, 0); // char 1 = right half
    let o = run(&r, &m, 1);
    assert!(o.bg[0][8].opaque && !o.bg[0][0].opaque);
}

#[test]
fn wide_map_wraps() {
    let (mut r, mut m) = setup(0);
    r.bgsc[0] = 1;
    r.bg_hofs[0] = 504;
    m.vram[0x400 + 31] = 1;
    m.vram[0x1000 + 9] = word(0xFF, 0);
    let o = run(&r, &m, 1);
    assert!(o.bg[0][0].opaque && o.bg[0][7].opaque && !o.bg[0][8].opaque);
}

#[test]
fn offset_per_tile_mode2() {
    let (mut r, mut m) = setup(2);
    r.bgsc[0] = 0x04; // BG1 map at 0x400
    m.vram[0] = 0x2000 | 16; // BG3 map: BG1 h offset 16
    m.vram[0x400 + 2] = 1;
    m.vram[0x1000 + 16 + 1] = word(0x80, 0);
    m.cgram[1] = 3;
    let o = run(&r, &m, 1);
    assert!(o.bg[0][8].opaque && !o.bg[0][9].opaque && !o.bg[0][0].opaque);
}

#[test]
fn mosaic_two() {
    let (mut r, mut m) = setup(0);
    r.mosaic = 0x11;
    m.vram[0] = 1;
    m.vram[0x1000 + 9] = word(0xAA, 0);
    let o = run(&r, &m, 2);
    assert!(o.bg[0][1].opaque && o.bg[0][3].opaque && o.bg[0][0].opaque);
}
