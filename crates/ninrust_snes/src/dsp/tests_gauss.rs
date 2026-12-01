use super::gauss::*;

/// Prints the table in Rust syntax. Run with:
/// `cargo test -p ninrust_snes print_gauss_table -- --ignored --nocapture`
/// The tests use floating point only to generate constants, never in emulation.
#[test]
#[ignore]
fn print_gauss_table() {
    let sigma = 0.55f64;
    let k = |n: usize| {
        let d = (512 - n) as f64 / 256.0;
        (-d * d / (2.0 * sigma * sigma)).exp()
    };
    let mut total = 0.0;
    for i in 0..256 {
        total += k(255 - i) + k(511 - i) + k(256 + i) + k(i);
    }
    let scale = 2048.0 / (total / 256.0);
    for row in 0..32 {
        let line: Vec<String> = (0..16)
            .map(|c| format!("{}", (k(row * 16 + c) * scale).round() as i32))
            .collect();
        println!("    {},", line.join(", "));
    }
}

#[test]
fn kernel_weights_sum_close_to_unity() {
    for i in 0..256 {
        let s = i32::from(GAUSS[255 - i])
            + i32::from(GAUSS[511 - i])
            + i32::from(GAUSS[256 + i])
            + i32::from(GAUSS[i]);
        assert!((s - 2048).abs() <= 40, "fraction {i}: sum {s}");
    }
}

#[test]
fn constant_window_stays_constant() {
    let win = [1000i16; 4];
    for frac in [0usize, 64, 128, 255] {
        let v = interpolate(&win, frac);
        assert!((v - 500).abs() <= 12, "frac {frac}: {v}");
    }
}
