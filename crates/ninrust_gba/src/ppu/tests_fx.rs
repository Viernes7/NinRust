use super::Ppu;
use super::bgr555_to_rgba;
use super::tests_obj::{px, run_line, setcol, sprite};

const RED: u16 = 0x001F;
const GREEN: u16 = 0x03E0;
const BLUE: u16 = 0x7C00;

/// Mode 3 bitmap filled with `c` on BG2 (priority 0).
fn bitmap(p: &mut Ppu, c: u16) {
    for i in 0..240 {
        p.vram_write16(0x0600_0000 + i * 2, c);
    }
}

fn bitmap_on(p: &mut Ppu, extra: u16) {
    p.write_io16(0, 0x0403 | extra);
}

#[test]
fn win0_inside_outside() {
    let mut p = Ppu::new();
    bitmap(&mut p, RED);
    setcol(&mut p, 0, BLUE);
    bitmap_on(&mut p, 0x2000);
    p.write_io16(0x40, 10 << 8 | 20);
    p.write_io16(0x44, 5);
    p.write_io16(0x48, 0x04); // inside: BG2
    p.write_io16(0x4A, 0); // outside: nothing
    run_line(&mut p, 0);
    assert_eq!(px(&p, 10, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 19, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 20, 0), bgr555_to_rgba(BLUE));
    assert_eq!(px(&p, 9, 0), bgr555_to_rgba(BLUE));
    run_line(&mut p, 5);
    assert_eq!(px(&p, 10, 5), bgr555_to_rgba(BLUE)); // y = 5 is exclusive
}

#[test]
fn win0_wraps_when_x1_greater_than_x2() {
    let mut p = Ppu::new();
    bitmap(&mut p, RED);
    setcol(&mut p, 0, BLUE);
    bitmap_on(&mut p, 0x2000);
    p.write_io16(0x40, 200 << 8 | 10);
    p.write_io16(0x44, 160);
    p.write_io16(0x48, 0x04);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 5, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 100, 0), bgr555_to_rgba(BLUE));
    assert_eq!(px(&p, 220, 0), bgr555_to_rgba(RED));
}

#[test]
fn win0_over_win1() {
    let mut p = Ppu::new();
    bitmap(&mut p, RED);
    setcol(&mut p, 0, BLUE);
    bitmap_on(&mut p, 0x6000);
    p.write_io16(0x40, 50);
    p.write_io16(0x42, 25 << 8 | 100);
    p.write_io16(0x44, 160);
    p.write_io16(0x46, 160);
    p.write_io16(0x48, 0x0004); // WIN0 shows BG2, WIN1 shows nothing
    run_line(&mut p, 0);
    assert_eq!(px(&p, 10, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 40, 0), bgr555_to_rgba(RED)); // WIN0 wins in the overlap
    assert_eq!(px(&p, 75, 0), bgr555_to_rgba(BLUE)); // WIN1 only: nothing shown
    assert_eq!(px(&p, 120, 0), bgr555_to_rgba(BLUE)); // outside both
}

#[test]
fn obj_window_mask() {
    let mut p = Ppu::new();
    for n in 0..128 {
        sprite(&mut p, n, 0x200, 0, 0);
    }
    bitmap(&mut p, RED);
    setcol(&mut p, 0, BLUE);
    setcol(&mut p, 256 + 1, GREEN);
    for i in 0..8 {
        p.vram_write32(0x0601_4000 + i * 4, 0x1111_1111);
    }
    sprite(&mut p, 0, 0x800, 30, 512); // OBJ-window mode sprite
    bitmap_on(&mut p, 0x9000);
    p.write_io16(0x4A, 0x0400); // inside OBJ window: BG2; outside: nothing
    run_line(&mut p, 0);
    assert_eq!(px(&p, 31, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 10, 0), bgr555_to_rgba(BLUE));
}

#[test]
fn alpha_blend_with_backdrop_and_effect_bit() {
    let mut p = Ppu::new();
    bitmap(&mut p, 0x000A); // red 10
    setcol(&mut p, 0, 0x0014 << 10); // blue 20
    bitmap_on(&mut p, 0);
    p.write_io16(0x50, 0x0004 | 0x0040 | 0x2000); // BG2 first, alpha, BD second
    p.write_io16(0x52, 8 | 8 << 8);
    run_line(&mut p, 0);
    let want = bgr555_to_rgba(5 | 10 << 10);
    assert_eq!(px(&p, 0, 0), want);
    // Window with the effect bit cleared disables blending.
    p.write_io16(0, 0x0403 | 0x2000);
    p.write_io16(0x40, 240);
    p.write_io16(0x44, 160);
    p.write_io16(0x48, 0x1F);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(0x000A));
}

#[test]
fn alpha_clamps_and_brighten_darken() {
    let mut p = Ppu::new();
    bitmap(&mut p, 0x001F); // red 31
    setcol(&mut p, 0, 0x001F);
    bitmap_on(&mut p, 0);
    p.write_io16(0x50, 0x0004 | 0x0040 | 0x2000);
    p.write_io16(0x52, 31 | 31 << 8); // clamped to 16 each
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(0x001F));
    bitmap(&mut p, 0x0008);
    p.write_io16(0x50, 0x0004 | 0x0080);
    p.write_io16(0x54, 8);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(19 | 15 << 5 | 15 << 10));
    p.write_io16(0x50, 0x0004 | 0x00C0);
    p.write_io16(0x54, 31); // clamped to 16 -> black
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(0));
}

#[test]
fn semi_transparent_obj_blends() {
    let mut p = Ppu::new();
    for n in 0..128 {
        sprite(&mut p, n, 0x200, 0, 0);
    }
    bitmap(&mut p, 0x0010 << 5); // green 16 on BG2
    setcol(&mut p, 256 + 1, 0x0010); // red 16
    for i in 0..8 {
        p.vram_write32(0x0601_4000 + i * 4, 0x1111_1111);
    }
    sprite(&mut p, 0, 0x400, 0, 512); // semi-transparent
    bitmap_on(&mut p, 0x1000);
    p.write_io16(0x50, 0x0400); // only BG2 as second target, no mode
    p.write_io16(0x52, 8 | 8 << 8);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(8 | 8 << 5));
    assert_eq!(px(&p, 20, 0), bgr555_to_rgba(0x0010 << 5));
}

#[test]
fn bg_mosaic_horizontal_and_vertical() {
    let mut p = Ppu::new();
    for y in 0..4u32 {
        for x in 0..8u32 {
            p.vram_write16(0x0600_0000 + (y * 240 + x) * 2, ((x + y * 8) as u16) + 1);
        }
    }
    p.write_io16(8 + 4, 0x40); // BG2CNT mosaic
    bitmap_on(&mut p, 0);
    p.write_io16(0x4C, 0x0011); // 2x2
    run_line(&mut p, 1);
    assert_eq!(px(&p, 1, 1), bgr555_to_rgba(1)); // x snapped to 0, y snapped to 0
    assert_eq!(px(&p, 2, 1), bgr555_to_rgba(3));
    run_line(&mut p, 2);
    assert_eq!(px(&p, 3, 2), bgr555_to_rgba(8 * 2 + 3));
}
