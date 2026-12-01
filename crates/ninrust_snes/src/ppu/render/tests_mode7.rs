use super::render_layers;
use crate::ppu::layers::LineLayers;
use crate::ppu::{PpuMemory, PpuRegs};

fn setup() -> (PpuRegs, PpuMemory) {
    let r = PpuRegs {
        bgmode: 7,
        m7a: 0x100,
        m7d: 0x100,
        ..PpuRegs::default()
    };
    (r, PpuMemory::new())
}

fn run(r: &PpuRegs, m: &PpuMemory) -> Box<LineLayers> {
    let mut o = Box::new(LineLayers::new());
    render_layers(r, m, 1, &mut o);
    o
}

#[test]
fn identity() {
    let (r, mut m) = setup();
    m.vram[0] = 1;
    m.vram[64 + 8 + 3] = 7 << 8;
    m.cgram[7] = 0x1111;
    let o = run(&r, &m);
    assert_eq!(o.bg[0][3].color, 0x1111);
    assert!(!o.bg[0][4].opaque);
}

#[test]
fn rotated_90() {
    let (mut r, mut m) = setup();
    r.m7a = 0;
    r.m7d = 0;
    r.m7b = 0x100;
    r.m7c = 0x100;
    m.vram[0] = 1;
    m.vram[64 + 5 * 8 + 1] = 9 << 8;
    m.cgram[9] = 0x2222;
    let o = run(&r, &m);
    assert_eq!(o.bg[0][5].color, 0x2222);
}

#[test]
fn outside_transparent_and_tile0() {
    let (mut r, mut m) = setup();
    r.m7hofs = 1000;
    m.vram[127] = 1;
    m.vram[64 + 8 + 7] = 5 << 8;
    m.vram[8] = 3 << 8;
    m.cgram[5] = 0x55;
    m.cgram[3] = 0x33;
    r.m7sel = 0x80;
    let o = run(&r, &m);
    assert_eq!(o.bg[0][23].color, 0x55);
    assert!(!o.bg[0][24].opaque);
    r.m7sel = 0xC0;
    let o = run(&r, &m);
    assert_eq!(o.bg[0][24].color, 0x33);
}

#[test]
fn direct_colour() {
    let (mut r, mut m) = setup();
    r.cgwsel = 1;
    m.vram[0] = 1;
    m.vram[64 + 8] = 0xFF << 8;
    let o = run(&r, &m);
    assert_eq!(o.bg[0][0].color, 28 | (28 << 5) | (24 << 10));
}
