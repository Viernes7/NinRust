//! Audio output helpers: integer linear-interpolation resampler (F9.3).

#[cfg(test)]
mod tests_audio;

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Converts stereo frames from `in_rate` to `out_rate` with linear
/// interpolation in fixed point (no floating point).
///
/// `phase` counts, in units of `1 / out_rate` input samples, how far the next
/// output lies past `prev`. Each output advances it by `in_rate`; each input
/// frame consumes `out_rate`.
pub struct Resampler {
    in_rate: u32,
    out_rate: u32,
    prev: [i16; 2],
    cur: [i16; 2],
    phase: u64,
    primed: bool,
    out: Vec<i16>,
}

impl Resampler {
    /// Creates a resampler (rates are clamped to at least 1 Hz).
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            in_rate: in_rate.max(1),
            out_rate: out_rate.max(1),
            prev: [0; 2],
            cur: [0; 2],
            phase: 0,
            primed: false,
            out: Vec::new(),
        }
    }

    /// Input and output rates.
    pub fn rates(&self) -> (u32, u32) {
        (self.in_rate, self.out_rate)
    }

    /// Pushes one input stereo frame.
    pub fn push(&mut self, frame: [i16; 2]) {
        if self.primed {
            self.prev = self.cur;
        } else {
            self.prev = frame;
            self.primed = true;
        }
        self.cur = frame;
        let out_rate = u64::from(self.out_rate);
        while self.phase < out_rate {
            let w = ((self.phase << 16) / out_rate) as i64;
            for ch in 0..2 {
                let a = i64::from(self.prev[ch]);
                let b = i64::from(self.cur[ch]);
                self.out.push((a + (((b - a) * w) >> 16)) as i16);
            }
            self.phase += u64::from(self.in_rate);
        }
        self.phase -= out_rate;
    }

    /// Appends the produced interleaved stereo samples to `out`.
    pub fn drain(&mut self, out: &mut Vec<i16>) {
        out.append(&mut self.out);
    }

    /// Saves the resampler state (pending output is dropped).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u32(self.in_rate);
        w.write_u32(self.out_rate);
        for s in self.prev.iter().chain(self.cur.iter()) {
            w.write_i16(*s);
        }
        w.write_u64(self.phase);
        w.write_bool(self.primed);
    }

    /// Loads the resampler state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.in_rate = r.read_u32()?.max(1);
        self.out_rate = r.read_u32()?.max(1);
        for s in self.prev.iter_mut().chain(self.cur.iter_mut()) {
            *s = r.read_i16()?;
        }
        self.phase = r.read_u64()?;
        self.primed = r.read_bool()?;
        self.out.clear();
        Ok(())
    }
}
