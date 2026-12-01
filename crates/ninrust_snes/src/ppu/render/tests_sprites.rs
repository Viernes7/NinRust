use super::render_layers;
use crate::ppu::layers::LineLayers;
use crate::ppu::{PpuMemory, PpuRegs};

fn setup() -> (PpuRegs, PpuMemory) {
    let mut m = PpuMemory::new();
    for i in 0..128 {
        m.oam[i * 4 + 1] = 0xF0; // off the visible lines
    }
    m.vram[0] = 0x00FF; // char 0 row 0: colour 1
    m.cgram[129] = 0x0101;
    (PpuRegs::default(), m)
}

fn run(r: &PpuRegs, m: &PpuMemory) -> Box<LineLayers> {
    let mut o = Box::new(LineLayers::new());
    render_layers(r, m, 1, &mut o);
    o
}

fn place(m: &mut PpuMemory, i: usize, x: u8, tile: u8) {
    m.oam[i * 4] = x;
    m.oam[i * 4 + 1] = 0;
    m.oam[i * 4 + 2] = tile;
}

#[test]
fn partially_visible_at_negative_x() {
    let (r, mut m) = setup();
    place(&mut m, 0, 0xFC, 0);
    m.oam[512] = 1;
    let o = run(&r, &m);
    assert!(o.obj[0].opaque && o.obj[3].opaque && !o.obj[4].opaque);
    assert_eq!(o.obj[0].color, 0x0101);
}

#[test]
fn range_over_with_33() {
    let (r, mut m) = setup();
    for i in 0..32 {
        place(&mut m, i, 0, 0);
    }
    assert!(!run(&r, &m).range_over);
    place(&mut m, 32, 0, 0);
    assert!(run(&r, &m).range_over);
}

#[test]
fn rotated_priority() {
    let (r, mut m) = setup();
    m.vram[16] = 0xFF00; // char 1: colour 2
    m.cgram[130] = 0x0202;
    place(&mut m, 0, 0, 0);
    place(&mut m, 1, 0, 1);
    assert_eq!(run(&r, &m).obj[0].color, 0x0101);
    m.oam_rotate = true;
    m.oam_reload = 2;
    assert_eq!(run(&r, &m).obj[0].color, 0x0202);
}
