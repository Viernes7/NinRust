//! Nonlinear APU mixer.

/// Mixes the five channel outputs into a value in roughly `0.0..=1.0`.
pub fn mix(pulse1: u8, pulse2: u8, triangle: u8, noise: u8, dmc: u8) -> f64 {
    let pulse_sum = f64::from(pulse1) + f64::from(pulse2);
    let pulse_out = if pulse_sum == 0.0 {
        0.0
    } else {
        95.88 / (8128.0 / pulse_sum + 100.0)
    };
    let tnd_sum =
        f64::from(triangle) / 8227.0 + f64::from(noise) / 12241.0 + f64::from(dmc) / 22638.0;
    let tnd_out = if tnd_sum == 0.0 {
        0.0
    } else {
        159.79 / (1.0 / tnd_sum + 100.0)
    };
    pulse_out + tnd_out
}
