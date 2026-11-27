//! Box-filter resampler with DC-blocking high-pass and low-pass filters.

use super::CPU_CLOCK_NTSC;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

const OUTPUT_SCALE: f64 = 30_000.0;
const HIGH_PASS_HZ: f64 = 90.0;
const LOW_PASS_HZ: f64 = 14_000.0;
/// Upper bound of buffered i16 values when the frontend never drains.
const MAX_BUFFERED: usize = 1 << 18;

/// Converts the per-CPU-cycle mixer output into interleaved stereo i16 samples.
#[derive(Debug, Clone)]
pub struct Resampler {
    sample_rate: u32,
    cycles_per_sample: f64,
    remaining: f64,
    sum: f64,
    hp_coef: f64,
    lp_coef: f64,
    hp_in: f64,
    hp_out: f64,
    lp: f64,
    buffer: Vec<i16>,
}

impl Resampler {
    /// Creates a resampler for the given output rate in Hz (NTSC CPU clock).
    pub fn new(sample_rate: u32) -> Self {
        Self::with_cpu_clock(sample_rate, CPU_CLOCK_NTSC)
    }

    /// Creates a resampler for the given output rate and CPU clock in Hz.
    pub fn with_cpu_clock(sample_rate: u32, cpu_clock: f64) -> Self {
        let sample_rate = sample_rate.clamp(1, 1_000_000);
        let cycles_per_sample = cpu_clock / f64::from(sample_rate);
        let dt = 1.0 / f64::from(sample_rate);
        let rc_hp = 1.0 / (2.0 * std::f64::consts::PI * HIGH_PASS_HZ);
        let rc_lp = 1.0 / (2.0 * std::f64::consts::PI * LOW_PASS_HZ);
        Self {
            sample_rate,
            cycles_per_sample,
            remaining: cycles_per_sample / 2.0,
            sum: 0.0,
            hp_coef: rc_hp / (rc_hp + dt),
            lp_coef: dt / (rc_lp + dt),
            hp_in: 0.0,
            hp_out: 0.0,
            lp: 0.0,
            buffer: Vec::with_capacity(8192),
        }
    }

    /// Output sample rate in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Feeds the mixer output of one CPU cycle.
    pub fn push(&mut self, x: f64) {
        if self.remaining >= 1.0 {
            self.sum += x;
            self.remaining -= 1.0;
        } else {
            let frac = self.remaining;
            let average = (self.sum + x * frac) / self.cycles_per_sample;
            self.emit(average);
            self.sum = x * (1.0 - frac);
            self.remaining = self.cycles_per_sample - (1.0 - frac);
        }
    }

    fn emit(&mut self, average: f64) {
        let high = self.hp_coef * (self.hp_out + average - self.hp_in);
        self.hp_in = average;
        self.hp_out = high;
        self.lp += self.lp_coef * (high - self.lp);
        let sample = (self.lp * OUTPUT_SCALE).round().clamp(-32768.0, 32767.0) as i16;
        if self.buffer.len() < MAX_BUFFERED {
            self.buffer.push(sample);
            self.buffer.push(sample);
        }
    }

    /// Appends the buffered samples to `out` and empties the buffer.
    pub fn drain(&mut self, out: &mut Vec<i16>) {
        out.extend_from_slice(&self.buffer);
        self.buffer.clear();
    }

    /// Serializes the filter state (not the pending samples).
    pub fn save(&self, w: &mut StateWriter) {
        w.write_u32(self.sample_rate);
        for v in [self.remaining, self.sum, self.hp_in, self.hp_out, self.lp] {
            w.write_u64(v.to_bits());
        }
    }

    /// Restores the filter state and discards pending samples.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let rate = r.read_u32()?;
        let mut v = [0.0f64; 5];
        for slot in &mut v {
            *slot = f64::from_bits(r.read_u64()?);
        }
        if rate == self.sample_rate && v.iter().all(|x| x.is_finite()) {
            [self.remaining, self.sum, self.hp_in, self.hp_out, self.lp] = v;
            self.buffer.clear();
            Ok(())
        } else {
            Err(ninrust_core::error::CoreError::StateMismatch(
                "APU sample rate or filter state invalid".into(),
            ))
        }
    }
}
