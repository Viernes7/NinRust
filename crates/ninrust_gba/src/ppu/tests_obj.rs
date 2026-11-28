use super::{Ppu, bgr555_to_rgba};

const RED: u16 = 0x001F;
const GREEN: u16 = 0x03E0;
const BLUE: u16 = 0x7C00;

pub(super) fn px(p: &Ppu, x: u32, y: u32) -> [u8; 4] {
    p.frame().pixel(x, y).unwrap_or([9; 4])
}

pub(super) fn run_line(p: &mut Ppu, y: u32) {
    let target = y * 1232 + 1006;
    let now = p.line * 1232 + p.cycle;
    let delta = if target > now {
        target - now
    } else {
        target + 280_896 - now
    };
    p.step(delta);
}

pub(super) fn setcol(p: &mut Ppu, i: u32, c: u16) {
    p.pal_write16(0x0500_0000 + i * 2, c);
}

fn obj_pal(p: &mut Ppu, i: u32, c: u16) {
    setcol(p, 256 + i, c);
}

/// Writes a sprite: 8x8 unless `a0`/`a1` say otherwise.
pub(super) fn sprite(p: &mut Ppu, n: u32, a0: u16, a1: u16, a2: u16) {
    p.oam_write16(n * 8, a0);
    p.oam_write16(n * 8 + 2, a1);
    p.oam_write16(n * 8 + 4, a2);
}

/// Hides every sprite (attr0 bit 9 without affine) so zeroed OAM does not draw.
fn hide_all(p: &mut Ppu) {
    for n in 0..128 {
        sprite(p, n, 0x200, 0, 0);
    }
}

/// Fills a 4bpp tile with palette index `n`.
fn tile4(p: &mut Ppu, tile: u32, n: u8) {
    for i in 0..8 {
        p.vram_write32(0x0601_0000 + tile * 32 + i * 4, u32::from(n) * 0x1111_1111);
    }
}

fn setup() -> Ppu {
    let mut p = Ppu::new();
    hide_all(&mut p);
    p.write_io16(0, 0x1000); // OBJ on, mode 0, 2D
    obj_pal(&mut p, 1, RED);
    obj_pal(&mut p, 2, GREEN);
    tile4(&mut p, 0, 1);
    p
}

#[test]
fn sprite_4bpp_draws() {
    let mut p = setup();
    sprite(&mut p, 0, 10, 20, 0);
    run_line(&mut p, 10);
    assert_eq!(px(&p, 20, 10), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 28, 10), bgr555_to_rgba(0));
    run_line(&mut p, 9);
    assert_eq!(px(&p, 20, 9), bgr555_to_rgba(0));
}

#[test]
fn sprite_flips() {
    let mut q = setup();
    // Only the leftmost pixel of the top row is green.
    q.vram_write32(0x0601_0000, 0x1111_1112);
    sprite(&mut q, 0, 0, 0, 0);
    run_line(&mut q, 0);
    assert_eq!(px(&q, 0, 0), bgr555_to_rgba(GREEN));
    sprite(&mut q, 0, 0, 0x1000, 0);
    run_line(&mut q, 0);
    assert_eq!(px(&q, 7, 0), bgr555_to_rgba(GREEN)); // hflip: pixel 0 moves to x = 7
    assert_eq!(px(&q, 0, 0), bgr555_to_rgba(RED));
}

#[test]
fn sprite_vflip() {
    let mut p = setup();
    tile4(&mut p, 0, 1);
    p.vram_write32(0x0601_0000 + 7 * 4, 0x2222_2222);
    sprite(&mut p, 0, 0, 0x2000, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(GREEN));
}

#[test]
fn sprite_8bpp() {
    let mut p = setup();
    setcol(&mut p, 256 + 5, BLUE);
    p.vram_write32(0x0601_0000, 0x0000_0005);
    sprite(&mut p, 0, 0x2000, 0, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(BLUE));
    assert_eq!(px(&p, 1, 0), bgr555_to_rgba(0));
}

#[test]
fn mapping_1d_vs_2d() {
    // 16x16 sprite, second tile row: 1D -> tile 2, 2D -> tile 32.
    let mut p = setup();
    tile4(&mut p, 2, 2);
    tile4(&mut p, 32, 1);
    obj_pal(&mut p, 3, BLUE);
    sprite(&mut p, 0, 0, 0x4000, 0);
    run_line(&mut p, 8);
    assert_eq!(px(&p, 0, 8), bgr555_to_rgba(RED)); // 2D: tile 32
    p.write_io16(0, 0x1040);
    run_line(&mut p, 8);
    assert_eq!(px(&p, 0, 8), bgr555_to_rgba(GREEN)); // 1D: tile 2
}

#[test]
fn x_wrap_and_y_wrap() {
    let mut p = setup();
    sprite(&mut p, 0, 0, 0x1FC, 0); // x = -4
    run_line(&mut p, 0);
    assert_eq!(px(&p, 3, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 4, 0), bgr555_to_rgba(0));
    sprite(&mut p, 0, 252, 0, 0); // y = 252 covers lines 252..260 -> 0..3
    run_line(&mut p, 3);
    assert_eq!(px(&p, 0, 3), bgr555_to_rgba(RED));
}

#[test]
fn priority_and_oam_order() {
    let mut p = setup();
    sprite(&mut p, 0, 0, 0, 0); // red, prio 0
    sprite(&mut p, 1, 0, 0, 1 << 10 | 1); // green tile 1? same prio check below
    tile4(&mut p, 1, 2);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED)); // lower prio number wins
    sprite(&mut p, 1, 0, 0, 1);
    sprite(&mut p, 2, 0, 0, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED)); // equal prio: lower index (0) wins
    sprite(&mut p, 0, 0, 0, 1 << 10);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(GREEN)); // sprite 1 now ahead
}

#[test]
fn obj_vs_bg_priority() {
    let mut p = setup();
    setcol(&mut p, 1, BLUE);
    p.write_io16(0, 0x1100);
    p.write_io16(8, 0x0100); // BG0 prio 0, char base 0, screen base 1
    p.vram_write32(0x0600_0000, 0x1111_1111);
    sprite(&mut p, 0, 0, 0, 0); // prio 0 ties with BG0: OBJ wins
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
    sprite(&mut p, 0, 0, 0, 1 << 10);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(BLUE));
}

#[test]
fn bitmap_mode_hides_low_tiles() {
    let mut p = setup();
    p.write_io16(0, 0x1403);
    sprite(&mut p, 0, 0, 0, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(0));
    tile4(&mut p, 512, 1);
    sprite(&mut p, 0, 0, 0, 512);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
}

fn affine(p: &mut Ppu, pa: i16, pd: i16) {
    p.oam_write16(6, pa as u16);
    p.oam_write16(14, 0);
    p.oam_write16(22, 0);
    p.oam_write16(30, pd as u16);
}

#[test]
fn affine_identity_scale_and_double() {
    let mut p = setup();
    affine(&mut p, 0x100, 0x100);
    sprite(&mut p, 0, 0x100, 0, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 0, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 8, 0), bgr555_to_rgba(0));
    // 2x scale (params 0x80): 16x16 on screen needs double size.
    affine(&mut p, 0x80, 0x80);
    sprite(&mut p, 0, 0x300, 0, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 15, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 16, 0), bgr555_to_rgba(0));
    // Without double size the same params clip at 8 pixels.
    sprite(&mut p, 0, 0x100, 0, 0);
    run_line(&mut p, 0);
    assert_eq!(px(&p, 7, 0), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 8, 0), bgr555_to_rgba(0));
}

#[test]
fn affine_double_size_bounds() {
    let mut p = setup();
    affine(&mut p, 0x100, 0x100);
    sprite(&mut p, 0, 0x300, 0, 0);
    run_line(&mut p, 0);
    // identity in a 16x16 box: the 8x8 texture is centred at 4..12.
    assert_eq!(px(&p, 3, 0), bgr555_to_rgba(0));
    run_line(&mut p, 4);
    assert_eq!(px(&p, 4, 4), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 11, 4), bgr555_to_rgba(RED));
    assert_eq!(px(&p, 12, 4), bgr555_to_rgba(0));
}

#[test]
fn obj_mosaic() {
    let mut p = setup();
    p.write_io16(0x4C, 0x0300); // OBJ H size 4
    // Pixel 0 green, rest red in the top row.
    p.vram_write32(0x0601_0000, 0x1111_1112);
    sprite(&mut p, 0, 0x1000, 0, 0);
    run_line(&mut p, 0);
    for x in 0..4 {
        assert_eq!(px(&p, x, 0), bgr555_to_rgba(GREEN));
    }
    assert_eq!(px(&p, 4, 0), bgr555_to_rgba(RED));
}
