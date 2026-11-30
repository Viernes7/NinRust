//! Sprite tests.

use super::tests_util::*;
use crate::vdp::color::{Shade, cram_to_rgb};

#[test]
fn sprite_basic_and_priority() {
    let (r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    fill_tile(&mut m, 2, 2);
    fill_tile(&mut m, 3, 3);
    put_name(&mut m, PLANE_A, 32, 0, 0, 2);
    put_name(&mut m, PLANE_B, 32, 1, 0, 3 | 0x8000);
    put_name(&mut m, PLANE_A, 32, 1, 0, 2);
    // Sprite at screen (0,0), 2x1 cells, low priority.
    put_sprite(&mut m, 0, 128, 0x4, 0, 1, 128);
    let o = render(&r, &m, 0);
    assert_eq!(o[0], rgb(&m, 1)); // sprite low over A low
    assert_eq!(o[8], rgb(&m, 3)); // B high over sprite low
    put_sprite(&mut m, 0, 128, 0x4, 0, 1 | 0x8000, 128);
    assert_eq!(render(&r, &m, 0)[8], rgb(&m, 2)); // sprite high wins
}

#[test]
fn sprite_flips_and_size() {
    let (r, mut m) = setup();
    col_tile(&mut m, 1);
    col_tile(&mut m, 2);
    put_sprite(&mut m, 0, 128, 0x4, 0, 1 | 0x0800, 128); // 2 cells wide, hflip
    let o = render(&r, &m, 0);
    assert_eq!(o[0], rgb(&m, 8));
    assert_eq!(o[15], rgb(&m, 1));
}

#[test]
fn sprite_limit_and_overflow() {
    let (r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    for n in 0..21 {
        put_sprite(
            &mut m,
            n,
            128,
            0,
            if n < 20 { n as u16 + 1 } else { 0 },
            1,
            128 + n as u16 * 8,
        );
    }
    let mut out = [0u32; 320];
    let f = super::render_line(&r, &m, 0, &mut out);
    assert!(f.sprite_overflow);
    assert_eq!(out[19 * 8], rgb(&m, 1));
    assert_ne!(out[20 * 8], rgb(&m, 1));
    let f2 = super::render_line(&r, &m, 20, &mut out);
    assert!(!f2.sprite_overflow);
}

#[test]
fn sprite_collision_and_x0_mask() {
    let (r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    put_sprite(&mut m, 0, 128, 0, 1, 1, 130);
    put_sprite(&mut m, 1, 128, 0, 0, 1, 134);
    let mut out = [0u32; 320];
    assert!(super::render_line(&r, &m, 0, &mut out).sprite_collision);
    // A sprite with X = 0 after another masks the following ones.
    put_sprite(&mut m, 1, 128, 0, 2, 1, 0);
    put_sprite(&mut m, 2, 128, 0, 0, 1, 134);
    let f = super::render_line(&r, &m, 0, &mut out);
    assert!(!f.sprite_collision);
}

#[test]
fn sprite_shadow_highlight_operators() {
    let (mut r, mut m) = setup();
    r.0[12] = 0x89;
    fill_tile(&mut m, 1, 1);
    fill_tile(&mut m, 2, 14);
    fill_tile(&mut m, 3, 15);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1 | 0x8000);
    put_name(&mut m, PLANE_A, 32, 1, 0, 1);
    put_sprite(&mut m, 0, 128, 0, 1, 2 | 0x6000, 128); // palette 3 colour 14
    put_sprite(&mut m, 1, 128, 0, 2, 3 | 0x6000, 136); // colour 15
    put_sprite(&mut m, 2, 128, 0, 0, 2 | 0x6000, 144); // colour 14 over no plane
    let o = render(&r, &m, 0);
    let c = |sh| cram_to_rgb(m.cram[1], sh);
    assert_eq!(o[0], c(Shade::Highlight)); // priority plane (normal) + highlight
    assert_eq!(o[8], c(Shade::Shadow)); // shadow operator
    assert_eq!(o[16], cram_to_rgb(m.cram[0], Shade::Normal)); // shadowed backdrop + highlight
}
