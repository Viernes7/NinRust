//! Projection command tests (parameter, raster, project, target).

use super::tests_dsp1::{recv, send};
use super::*;

const PARAMS: [i16; 7] = [1000, 2000, 0, 0x100, 0x80, 0, 0x2000];

#[test]
fn raster_rows_are_coherent_for_centered_plane() {
    let mut d = Dsp1::new();
    send(&mut d, 0x02, &PARAMS);
    let _ = recv(&mut d, 4);
    send(&mut d, 0x0A, &[20]);
    let mut prev = i16::MAX;
    for _ in 0..5 {
        let r = recv(&mut d, 4);
        assert_eq!((r[1], r[2]), (0, 0), "no rotation at azimuth 0");
        assert!(
            r[3] >= r[0],
            "vertical scale carries the 1/cos(zenith) factor"
        );
        assert!(r[0] > 0 && r[0] <= prev, "scale shrinks towards the viewer");
        prev = r[0];
    }
}

#[test]
fn rotated_plane_is_antisymmetric() {
    let mut d = Dsp1::new();
    let mut p = PARAMS;
    p[5] = 0x2000;
    send(&mut d, 0x02, &p);
    let _ = recv(&mut d, 4);
    send(&mut d, 0x0A, &[30]);
    let r = recv(&mut d, 4);
    // B = -C / cos(Azs) and D = A / cos(Azs): the rotation part is antisymmetric.
    assert!((i32::from(r[1]) * i32::from(r[0]) + i32::from(r[2]) * i32::from(r[3])).abs() < 2000);
    assert!(r[1] < 0 && r[2] > 0);
}

/// Regression (Super Mario Kart): `Azs` is a zenith angle. With the values the game
/// sends the horizon lies above the screen centre, the matrix is far from zero on every
/// row and the scale shrinks towards the viewer; reading `Azs` as an elevation (as an
/// earlier model did) produced an all-zero matrix and a flat mode 7 picture.
#[test]
fn zenith_angle_convention_gives_a_perspective_matrix() {
    let mut d = Dsp1::new();
    send(&mut d, 0x02, &[2048, 3936, 0, 2176, 512, 0, 0x2A00]);
    let out = recv(&mut d, 4);
    assert_eq!(out[0], 0, "no clipping of the zenith angle");
    assert!((out[1] + 306).abs() <= 2, "horizon row {}", out[1]);
    assert!(
        (out[2] - 2048).abs() <= 2 && (out[3] - 3936).abs() <= 2,
        "{out:?}"
    );
    send(&mut d, 0x0A, &[-60]);
    let first = recv(&mut d, 4);
    let second = recv(&mut d, 4);
    assert!(first[0] > 100 && first[3] > first[0], "{first:?}");
    assert!(second[0] < first[0], "{second:?}");
    assert_eq!((first[1], first[2]), (0, 0));
}

#[test]
fn project_axis_point_is_screen_centre() {
    let mut d = Dsp1::new();
    let mut p = PARAMS;
    p[6] = 0x4000;
    send(&mut d, 0x02, &p);
    let _ = recv(&mut d, 4);
    send(&mut d, 0x06, &[1000, 2000, 0]);
    let r = recv(&mut d, 3);
    assert!(r[0].abs() <= 2 && r[1].abs() <= 2, "{r:?}");
    assert!(r[2] > 0);
}

#[test]
fn target_inverts_project() {
    let mut d = Dsp1::new();
    send(&mut d, 0x02, &PARAMS);
    let _ = recv(&mut d, 4);
    send(&mut d, 0x06, &[1100, 2300, 0]);
    let r = recv(&mut d, 3);
    send(&mut d, 0x0E, &[r[0], r[1]]);
    let t = recv(&mut d, 2);
    assert!(
        (t[0] - 1100).abs() <= 20 && (t[1] - 2300).abs() <= 20,
        "{r:?} {t:?}"
    );
}

#[test]
fn attitude_objective_subjective_roundtrip() {
    let mut d = Dsp1::new();
    send(&mut d, 0x01, &[0x7FFF, 0x1000, 0x0800, 0x0400]);
    send(&mut d, 0x0D, &[1000, 2000, 3000]);
    let o = recv(&mut d, 3);
    send(&mut d, 0x03, &o);
    let s = recv(&mut d, 3);
    for (a, b) in s.iter().zip([1000i16, 2000, 3000]) {
        assert!((a - b).abs() <= 8, "{s:?}");
    }
}

/// Camera of the Super Mario Kart table generator: `F`, `Lfe`, `Les`, `Aas`, `Azs`.
fn smk_params(aas: i16) -> [i16; 7] {
    [2176, 10144, 0, 64, 256, aas, 13312]
}

/// Flushes the pending raster row the way the game does: four words written to the port.
fn flush_raster(d: &mut Dsp1) {
    for _ in 0..4 {
        d.write_data(0x00);
        d.write_data(0x80);
    }
}

/// One table-generator pass of the game: Parameter, Raster from row `-74`, read the first
/// row, then flush the row that is pending.
fn smk_first_row(d: &mut Dsp1, aas: i16) -> Vec<i16> {
    send(d, 0x02, &smk_params(aas));
    let _ = recv(d, 4);
    send(d, 0x0A, &[-74]);
    let row = recv(d, 4);
    flush_raster(d);
    row
}

/// Regression (Super Mario Kart): the rotation tables are built with one raster pass per
/// azimuth step, using the exact inputs the game sends.
#[test]
fn smk_raster_rows_follow_the_azimuth() {
    let mut d = Dsp1::new();
    let r = smk_first_row(&mut d, 0);
    assert!(
        (r[0] - 1535).abs() <= 2 && (r[3] - 5290).abs() <= 4,
        "{r:?}"
    );
    assert_eq!((r[1], r[2]), (0, 0), "no rotation at azimuth 0");

    let r = smk_first_row(&mut d, 512);
    assert!(
        (r[0] - 1534).abs() <= 2 && (r[3] - 5284).abs() <= 4,
        "{r:?}"
    );
    assert!((r[2] - 75).abs() <= 2 && (r[1] + 259).abs() <= 3, "{r:?}");

    let r = smk_first_row(&mut d, 8192);
    assert!(
        (r[0] - r[2]).abs() <= 1 && (r[1] + r[3]).abs() <= 1,
        "45 degrees {r:?}"
    );
}

/// Regression (Super Mario Kart): after the last raster row the game writes four words
/// (`8000` four times) to flush the pending row and then sends the next command at once.
/// The flush bytes must not start a command, or the following Parameter command is lost
/// and every other azimuth step of the table stays empty (flat, streaky top view).
#[test]
fn raster_flush_writes_return_to_command_wait() {
    let mut d = Dsp1::new();
    send(&mut d, 0x02, &smk_params(0));
    let _ = recv(&mut d, 4);
    send(&mut d, 0x0A, &[-74]);
    for _ in 0..96 {
        let _ = recv(&mut d, 4);
    }
    flush_raster(&mut d);
    assert_eq!(d.read_status() & 0x40, 0, "no word half transferred");
    send(&mut d, 0x02, &smk_params(256));
    let out = recv(&mut d, 4);
    assert_eq!((out[0], out[1]), (0, -77), "Parameter ran: {out:?}");
    send(&mut d, 0x0A, &[-74]);
    let r = recv(&mut d, 4);
    assert!((r[0] - 1535).abs() <= 2 && (r[2] - 37).abs() <= 2, "{r:?}");
}
