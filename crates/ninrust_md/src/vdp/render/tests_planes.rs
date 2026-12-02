//! Plane, window, scroll and compositing tests.

use super::tests_util::*;

#[test]
fn tile_in_plane_a_origin() {
    let (r, mut m) = setup();
    col_tile(&mut m, 1);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1);
    let o = render(&r, &m, 0);
    for (x, px) in o.iter().enumerate().take(8) {
        assert_eq!(*px, rgb(&m, x + 1));
    }
    assert_eq!(o[8], rgb(&m, 0)); // transparent -> backdrop
}

#[test]
fn flips() {
    let (r, mut m) = setup();
    col_tile(&mut m, 1);
    row_tile(&mut m, 2);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1 | 0x0800);
    put_name(&mut m, PLANE_A, 32, 1, 0, 2 | 0x1000 | 0x2000);
    let o = render(&r, &m, 0);
    assert_eq!(o[0], rgb(&m, 8));
    assert_eq!(o[7], rgb(&m, 1));
    assert_eq!(o[8], rgb(&m, 16 + 8)); // vflip: row 0 shows colour 8, palette 1
    assert_eq!(render(&r, &m, 7)[8], rgb(&m, 16 + 1));
}

#[test]
fn hscroll_per_line() {
    let (mut r, mut m) = setup();
    r.0[11] = 3;
    col_tile(&mut m, 1);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1);
    m.write_vram_word(HSCROLL as u16 + 4, 3); // line 1, plane A
    let o0 = render(&r, &m, 0);
    let o1 = render(&r, &m, 1);
    assert_eq!(o0[0], rgb(&m, 1));
    assert_eq!(o1[3], rgb(&m, 1));
    assert_eq!(o1[0], rgb(&m, 0));
}

#[test]
fn vscroll_per_column() {
    let (mut r, mut m) = setup();
    r.0[11] = 4;
    row_tile(&mut m, 1);
    for cy in 0..4 {
        put_name(&mut m, PLANE_A, 32, 0, cy, 1);
        put_name(&mut m, PLANE_A, 32, 2, cy, 1);
    }
    m.vsram[2] = 2; // column 1 (cells 2-3), plane A
    let o = render(&r, &m, 0);
    assert_eq!(o[0], rgb(&m, 1));
    assert_eq!(o[16], rgb(&m, 3));
}

#[test]
fn window_replaces_plane_a() {
    let (mut r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    fill_tile(&mut m, 2, 2);
    for cx in 0..40 {
        put_name(&mut m, PLANE_A, 32, cx % 32, 0, 1);
        put_name(&mut m, WINDOW, 64, cx, 0, 2);
    }
    r.0[17] = 0x80 | 2; // right of cell 4
    let o = render(&r, &m, 0);
    assert_eq!(o[31], rgb(&m, 1));
    assert_eq!(o[32], rgb(&m, 2));
    r.0[17] = 0;
    r.0[18] = 2; // lines above cell row 2 (units of 1 cell)
    assert_eq!(render(&r, &m, 0)[0], rgb(&m, 2));
    assert_eq!(render(&r, &m, 16)[0], rgb(&m, 0));
}

#[test]
fn priority_a_b() {
    let (r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    fill_tile(&mut m, 2, 2);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1);
    put_name(&mut m, PLANE_B, 32, 0, 0, 2);
    assert_eq!(render(&r, &m, 0)[0], rgb(&m, 1)); // A over B
    put_name(&mut m, PLANE_B, 32, 0, 0, 2 | 0x8000);
    assert_eq!(render(&r, &m, 0)[0], rgb(&m, 2)); // B high over A low
    put_name(&mut m, PLANE_A, 32, 0, 0, 1 | 0x8000);
    assert_eq!(render(&r, &m, 0)[0], rgb(&m, 1)); // A high wins again
}

#[test]
fn display_off_and_left_mask() {
    let (mut r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1);
    put_name(&mut m, PLANE_A, 32, 1, 0, 1);
    r.0[7] = 5;
    r.0[0] = 0x20;
    let o = render(&r, &m, 0);
    assert_eq!(o[7], rgb(&m, 5));
    assert_eq!(o[8], rgb(&m, 1));
    r.0[1] = 0;
    assert!(render(&r, &m, 0)[..320].iter().all(|&p| p == rgb(&m, 5)));
}

#[test]
fn h32_writes_only_256() {
    let (mut r, m) = setup();
    r.0[12] = 0;
    let o = render(&r, &m, 0);
    assert_eq!(o[255], rgb(&m, 0));
    assert_eq!(o[256], 0xDEAD_BEEF);
}

#[test]
fn shadow_highlight_planes() {
    let (mut r, mut m) = setup();
    r.0[12] = 0x89;
    fill_tile(&mut m, 1, 1);
    put_name(&mut m, PLANE_A, 32, 0, 0, 1);
    put_name(&mut m, PLANE_A, 32, 1, 0, 1 | 0x8000);
    let sh = crate::vdp::color::cram_to_rgb(m.cram[1], crate::vdp::color::Shade::Shadow);
    let o = render(&r, &m, 0);
    assert_eq!(o[0], sh);
    assert_eq!(o[8], rgb(&m, 1));
}
