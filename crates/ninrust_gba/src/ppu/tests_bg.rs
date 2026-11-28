use super::{Ppu, bgr555_to_rgba};

const RED: u16 = 0x001F;
const GREEN: u16 = 0x03E0;
const BLUE: u16 = 0x7C00;

fn px(p: &Ppu, x: u32, y: u32) -> [u8; 4] {
    p.frame().pixel(x, y).unwrap_or([9; 4])
}

fn run_line(p: &mut Ppu, y: u32) {
    p.step(y * 1232 + 1006);
}

fn setcol(p: &mut Ppu, i: u32, c: u16) {
    p.pal_write16(0x0500_0000 + i * 2, c);
}

#[test]
fn color_conversion() {
    assert_eq!(bgr555_to_rgba(0x7FFF), [255, 255, 255, 255]);
    assert_eq!(bgr555_to_rgba(0x0001), [8, 0, 0, 255]);
}

#[test]
fn forced_blank_is_white() {
    let mut p = Ppu::new();
    p.write_io16(0, 0x80);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 5, 0), [255; 4]);
}

#[test]
fn backdrop_when_nothing_enabled() {
    let mut p = Ppu::new();
    setcol(&mut p, 0, GREEN);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(GREEN));
}

#[test]
fn mode3_pixel() {
    let mut p = Ppu::new();
    p.write_io16(0, 0x0403);
    p.vram_write16(0x0600_0000 + (2 * 240 + 7) * 2, RED);
    run_line(&mut p, 2);
    assert_eq!(px(&p, 7, 2), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 8, 2), bgr555_to_rgba(0));
}

#[test]
fn mode4_frame_select() {
    let mut p = Ppu::new();
    setcol(&mut p, 1, RED);
    setcol(&mut p, 2, BLUE);
    p.vram_write8(0x0600_0000, 1); // byte write allowed in BG area of mode 4
    p.vram_write16(0x0600_A000, 0x0002);
    p.write_io16(0, 0x0404);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
    let mut q = Ppu::new();
    setcol(&mut q, 2, BLUE);
    q.vram_write16(0x0600_A000, 0x0002);
    q.write_io16(0, 0x0414);
    run_line(&mut q, 0);
    assert_eq!(px(&q, 0, 0), bgr555_to_rgba(BLUE));
}

#[test]
fn mode5_bounds() {
    let mut p = Ppu::new();
    setcol(&mut p, 0, GREEN);
    p.write_io16(0, 0x0405);
    for x in 0..160 {
        p.vram_write16(0x0600_0000 + (127 * 160 + x) * 2, RED);
    }
    run_line(&mut p, 127);
    assert_eq!(px(&p, 159, 127), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 160, 127), bgr555_to_rgba(GREEN));
    let mut q = Ppu::new();
    setcol(&mut q, 0, GREEN);
    q.write_io16(0, 0x0405);
    run_line(&mut q, 128);
    assert_eq!(px(&q, 0, 128), bgr555_to_rgba(GREEN));
}

/// BG0 4bpp, char base 0, screen base 8 (0x4000).
fn text_setup(p: &mut Ppu) {
    p.write_io16(0, 0x0100);
    p.write_io16(0x08, 8 << 8);
    setcol(p, 1, RED);
    setcol(p, 2, BLUE);
    setcol(p, 0x11, GREEN);
}

#[test]
fn text_4bpp_flips_and_scroll() {
    let mut p = Ppu::new();
    text_setup(&mut p);
    // tile 1: row 0 pixel 0 = color 1, pixel 1 = color 2
    p.vram_write32(0x0600_0020, 0x0000_0021);
    p.vram_write16(0x0600_4000, 1);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 1, 0), bgr555_to_rgba(BLUE));
    assert_eq!(px(&p, 2, 0), bgr555_to_rgba(0));
    // hflip + vflip: pixel (7,7) shows tile pixel (0,0)
    let mut q = Ppu::new();
    text_setup(&mut q);
    q.vram_write32(0x0600_0020, 0x0000_0021);
    q.vram_write16(0x0600_4000, 1 | 0x400 | 0x800);
    run_line(&mut q, 7);
    assert_eq!(px(&q, 7, 7), bgr555_to_rgba(RED));
    assert_eq!(px(&q, 6, 7), bgr555_to_rgba(BLUE));
    // scroll wrap: hofs 255 shows tile column 31 first, column 0 at x=1
    let mut s = Ppu::new();
    text_setup(&mut s);
    s.vram_write32(0x0600_0020, 0x0000_0021);
    s.vram_write16(0x0600_4000, 1);
    s.write_io16(0x10, 255);
    run_line(&mut s, 0);
    assert_eq!(px(&s, 0, 0), bgr555_to_rgba(0));
    assert_eq!(px(&s, 1, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&s, 2, 0), bgr555_to_rgba(BLUE));
    // vertical scroll: vofs 8 shows map row 1 at line 0
    let mut v = Ppu::new();
    text_setup(&mut v);
    v.vram_write32(0x0600_0020, 0x0000_0021);
    v.vram_write16(0x0600_4000 + 64, 1);
    v.write_io16(0x12, 8);
    run_line(&mut v, 0);
    assert_eq!(px(&v, 0, 0), bgr555_to_rgba(RED));
}

#[test]
fn text_palette_bank_and_8bpp() {
    let mut q = Ppu::new();
    q.write_io16(0, 0x0100);
    q.write_io16(0x08, (8 << 8) | 0x80);
    setcol(&mut q, 5, BLUE);
    q.vram_write32(0x0600_0040 + 4, 0x0000_0500); // tile 1 row 0: x=5 -> 5
    q.vram_write16(0x0600_4000, 1);
    run_line(&mut q, 0);
    assert_eq!(px(&q, 5, 0), bgr555_to_rgba(BLUE));
    assert_eq!(px(&q, 4, 0), bgr555_to_rgba(0));
    let mut r = Ppu::new();
    text_setup(&mut r);
    r.vram_write32(0x0600_0020, 1);
    r.vram_write16(0x0600_4000, 1 | (1 << 12));
    run_line(&mut r, 0);
    assert_eq!(px(&r, 0, 0), bgr555_to_rgba(GREEN));
}

#[test]
fn text_512_wide_block_selection() {
    let mut p = Ppu::new();
    text_setup(&mut p);
    p.write_io16(0x08, (8 << 8) | (1 << 14)); // 512x256
    p.vram_write32(0x0600_0020, 0x0000_0001);
    // block 1 (0x4800), tile at map column 0 -> pixel x=256
    p.vram_write16(0x0600_4800, 1);
    p.write_io16(0x10, 256);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
    let mut q = Ppu::new();
    text_setup(&mut q);
    q.write_io16(0x08, (8 << 8) | (2 << 14));
    q.vram_write32(0x0600_0020, 1);
    q.vram_write16(0x0600_4800, 1);
    q.write_io16(0x12, 256);
    run_line(&mut q, 0);
    assert_eq!(px(&q, 0, 0), bgr555_to_rgba(RED));
}

/// Mode 2, BG2 affine 128x128, char base 0, screen base 8; tile 1 solid color 1.
fn affine_setup(p: &mut Ppu, wrap: bool) {
    p.write_io16(0, 0x0402);
    p.write_io16(0x0C, (8 << 8) | if wrap { 0x2000 } else { 0 });
    setcol(p, 1, RED);
    for i in 0..16 {
        p.vram_write32(0x0600_0040 + i * 4, 0x0101_0101);
    }
    p.vram_write16(0x0600_4000, 0x0001); // map (0,0)=1, (1,0)=0
}

#[test]
fn affine_identity_and_clip() {
    let mut p = Ppu::new();
    affine_setup(&mut p, false);
    run_line(&mut p, 3);
    assert_eq!(px(&p, 0, 3), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 7, 3), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 8, 3), bgr555_to_rgba(0));
    assert_eq!(px(&p, 200, 3), bgr555_to_rgba(0));
}

#[test]
fn affine_wrap() {
    let mut p = Ppu::new();
    affine_setup(&mut p, true);
    p.write_io16(0x28, 0xFF00); // X ref = -1.0 low half
    p.write_io16(0x2A, 0x0FFF);
    run_line(&mut p, 0);
    // x=0 samples tx=-1 -> 127 (empty tile), x=1 samples tx=0 (red)
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(0));
    assert_eq!(px(&p, 1, 0), bgr555_to_rgba(RED));
    // x=128 wraps back to tx=127... x=129 -> tx=0 again
    assert_eq!(px(&p, 129, 0), bgr555_to_rgba(RED));
}

#[test]
fn reference_latch_and_increment() {
    let mut p = Ppu::new();
    p.write_io16(0x2C, 0x0200); // Y ref = 2.0, internal reloads at once
    p.write_io16(0x22, 0x0100); // PB = 1.0
    p.write_io16(0x26, 0x0300); // PD = 3.0
    assert_eq!(p.ref_y[0], 0x200);
    p.step(1006 + 1232 * 2); // renders lines 0..=2
    assert_eq!(p.ref_x[0], 3 * 0x100);
    assert_eq!(p.ref_y[0], 0x200 + 3 * 0x300);
    p.step(1232 * 160); // reaches line 160 -> latch
    assert_eq!(p.ref_x[0], 0);
    assert_eq!(p.ref_y[0], 0x200);
}

#[test]
fn priority_compose() {
    let mut p = Ppu::new();
    p.write_io16(0, 0x0300);
    p.write_io16(0x08, (8 << 8) | 1); // BG0 prio 1
    p.write_io16(0x0A, 9 << 8); // BG1 prio 0
    setcol(&mut p, 1, RED);
    setcol(&mut p, 2, BLUE);
    setcol(&mut p, 3, GREEN);
    p.vram_write32(0x0600_0020, 0x0000_0021); // tile 1: RED, BLUE
    p.vram_write32(0x0600_0040, 0x0000_0003); // tile 2: GREEN, transparent
    p.vram_write16(0x0600_4000, 1);
    p.vram_write16(0x0600_4800, 2);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(GREEN));
    assert_eq!(px(&p, 1, 0), bgr555_to_rgba(BLUE));
    // equal priority: lower BG number wins
    p.write_io16(0x08, 8 << 8);
    p.step(1232 * 228);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
}
