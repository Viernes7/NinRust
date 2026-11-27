//! Output stage: box-filter resampling and an integer DC-blocking high-pass.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// M-cycles per second at normal speed.
const CPU_RATE: u32 = 1_048_576;
/// Fractional bits of the high-pass capacitor.
const CAP_FRACTION: u32 = 12;
/// High-pass time constant is `1 << CAP_SHIFT` output samples.
const CAP_SHIFT: u32 = 10;

/// DC-blocking high-pass filter for one side.
#[derive(Debug, Clone, Default)]
struct HighPass {
    cap: i32,
}

impl HighPass {
    fn process(&mut self, input: i32) -> i32 {
        let rounding = 1 << (CAP_FRACTION - 1);
        let out = input.wrapping_sub(self.cap.wrapping_add(rounding) >> CAP_FRACTION);
        let target = input << CAP_FRACTION;
        let diff = target.wrapping_sub(self.cap);
        self.cap = self
            .cap
            .wrapping_add(diff.wrapping_add((1 << (CAP_SHIFT - 1)) - 1) >> CAP_SHIFT);
        out
    }
}

/// Resampler and filter producing interleaved stereo i16 frames.
#[derive(Debug, Clone)]
pub(super) struct Mixer {
    rate: u32,
    acc: u32,
    sum_l: i64,
    sum_r: i64,
    count: u32,
    hp_l: HighPass,
    hp_r: HighPass,
}

impl Mixer {
    /// Creates a mixer that emits `rate` frames per second.
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            acc: 0,
            sum_l: 0,
            sum_r: 0,
            count: 0,
            hp_l: HighPass::default(),
            hp_r: HighPass::default(),
        }
    }

    /// Feeds one M-cycle of output; appends a frame to `out` when due.
    pub fn push(&mut self, left: i32, right: i32, out: &mut Vec<i16>) {
        self.sum_l += i64::from(left);
        self.sum_r += i64::from(right);
        self.count += 1;
        self.acc = self.acc.wrapping_add(self.rate);
        if self.acc < CPU_RATE {
            return;
        }
        self.acc -= CPU_RATE;
        let n = i64::from(self.count.max(1));
        let avg_l = i32::try_from(self.sum_l / n).unwrap_or(0);
        let avg_r = i32::try_from(self.sum_r / n).unwrap_or(0);
        self.sum_l = 0;
        self.sum_r = 0;
        self.count = 0;
        out.push(clamp_i16(self.hp_l.process(avg_l)));
        out.push(clamp_i16(self.hp_r.process(avg_r)));
    }

    /// Serializes the mixer.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_u32(self.acc);
        w.write_u64(self.sum_l as u64);
        w.write_u64(self.sum_r as u64);
        w.write_u32(self.count);
        w.write_i32(self.hp_l.cap);
        w.write_i32(self.hp_r.cap);
    }

    /// Restores the mixer.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.acc = r.read_u32()?.min(CPU_RATE);
        self.sum_l = r.read_u64()? as i64;
        self.sum_r = r.read_u64()? as i64;
        self.count = r.read_u32()?;
        self.hp_l.cap = r.read_i32()?;
        self.hp_r.cap = r.read_i32()?;
        Ok(())
    }
}

fn clamp_i16(v: i32) -> i16 {
    i16::try_from(v.clamp(-32768, 32767)).unwrap_or(0)
}
