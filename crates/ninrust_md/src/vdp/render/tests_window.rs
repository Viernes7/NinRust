//! Window plane split tests: register units for the horizontal and vertical splits.

use super::tests_util::*;

/// Plane A tile 1 (colour 1) and window tile 2 (colour 2) on the first rows.
fn setup_window() -> (crate::vdp::VdpRegs, crate::vdp::VdpMemory) {
    let (r, mut m) = setup();
    fill_tile(&mut m, 1, 1);
    fill_tile(&mut m, 2, 2);
    for cy in 0..8 {
        for cx in 0..40 {
            put_name(&mut m, PLANE_A, 32, cx % 32, cy, 1);
            put_name(&mut m, WINDOW, 64, cx, cy, 2);
        }
    }
    (r, m)
}

#[test]
fn window_top_uses_one_cell_units() {
    let (mut r, m) = setup_window();
    r.0[18] = 0x03; // window above cell row 3 (lines 0..24)
    assert_eq!(render(&r, &m, 0)[0], rgb(&m, 2));
    assert_eq!(render(&r, &m, 23)[0], rgb(&m, 2));
    assert_eq!(render(&r, &m, 24)[0], rgb(&m, 1));
}

#[test]
fn window_bottom_uses_one_cell_units() {
    let (mut r, m) = setup_window();
    r.0[18] = 0x83; // window from cell row 3 downwards (lines >= 24)
    assert_eq!(render(&r, &m, 23)[0], rgb(&m, 1));
    assert_eq!(render(&r, &m, 24)[0], rgb(&m, 2));
    assert_eq!(render(&r, &m, 100)[0], rgb(&m, 0)); // window cell row 12 is empty
}

#[test]
fn window_horizontal_uses_two_cell_units() {
    let (mut r, m) = setup_window();
    r.0[17] = 0x02; // window left of cell 4 (32 pixels)
    let o = render(&r, &m, 0);
    assert_eq!(o[0], rgb(&m, 2));
    assert_eq!(o[31], rgb(&m, 2));
    assert_eq!(o[32], rgb(&m, 1));
}
