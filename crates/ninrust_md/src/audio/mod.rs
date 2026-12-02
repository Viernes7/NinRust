//! Audio mixer: resamples YM2612 and PSG output to the host rate, mixes and filters.

mod resampler;

#[cfg(test)]
mod tests_audio;

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};
use resampler::{MAX_PENDING, Resampler, keep_newest};

/// YM2612 sample rate divider (one sample every 1008 MCLK).
const YM_DIVIDER: u32 = 1008;
/// PSG sample rate divider (one sample every 240 MCLK).
const PSG_DIVIDER: u32 = 240;
/// Low-pass coefficient numerator over 64 (about 3.4 kHz at 48 kHz).
const LOWPASS_NUM: i64 = 23;

/// Mixes the YM2612 and PSG streams into 16-bit stereo output.
#[derive(Debug, Clone)]
pub struct AudioMixer {
    ym: Resampler,
    psg: Resampler,
    /// Low-pass filter state (left, right).
    filter: [i64; 2],
    ym_out: Vec<(i32, i32)>,
    psg_out: Vec<(i32, i32)>,
}

impl AudioMixer {
    /// Creates a mixer for a master clock `mclk` (Hz) and output rate `out_rate` (Hz).
    pub fn new(mclk: u32, out_rate: u32) -> Self {
        Self {
            ym: Resampler::new(mclk, YM_DIVIDER, out_rate),
            psg: Resampler::new(mclk, PSG_DIVIDER, out_rate),
            filter: [0; 2],
            ym_out: Vec::new(),
            psg_out: Vec::new(),
        }
    }

    /// Queues interleaved stereo YM2612 samples.
    pub fn push_ym(&mut self, samples: &[i32]) {
        self.ym.push(samples);
    }

    /// Queues interleaved stereo PSG samples.
    pub fn push_psg(&mut self, samples: &[i32]) {
        self.psg.push(samples);
    }

    /// Serialises resampler phases, pending samples and the filter history.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.ym.save_state(w);
        self.psg.save_state(w);
        for f in self.filter {
            w.write_u64(f as u64);
        }
        resampler::write_pairs(w, &self.ym_out);
        resampler::write_pairs(w, &self.psg_out);
    }

    /// Restores the state written by [`AudioMixer::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ym.load_state(r)?;
        self.psg.load_state(r)?;
        for f in &mut self.filter {
            *f = r.read_u64()? as i64;
        }
        self.ym_out = resampler::read_pairs(r)?;
        self.psg_out = resampler::read_pairs(r)?;
        // States written before the surplus was bounded may carry a long backlog.
        self.trim_pending();
        Ok(())
    }

    /// Drops all pending audio and filter history.
    pub fn reset(&mut self) {
        self.ym.reset();
        self.psg.reset();
        self.filter = [0; 2];
        self.ym_out.clear();
        self.psg_out.clear();
    }

    /// Appends mixed interleaved stereo i16 samples to `out`.
    pub fn drain(&mut self, out: &mut Vec<i16>) {
        self.ym.produce(&mut self.ym_out);
        self.psg.produce(&mut self.psg_out);
        let n = match (self.ym.is_active(), self.psg.is_active()) {
            (true, true) => self.ym_out.len().min(self.psg_out.len()),
            (true, false) => self.ym_out.len(),
            (false, true) => self.psg_out.len(),
            (false, false) => 0,
        };
        for i in 0..n {
            let (yl, yr) = self.ym_out.get(i).copied().unwrap_or((0, 0));
            let (pl, pr) = self.psg_out.get(i).copied().unwrap_or((0, 0));
            let l = i64::from(yl) + i64::from(pl / 2);
            let r = i64::from(yr) + i64::from(pr / 2);
            out.push(self.lowpass(0, l));
            out.push(self.lowpass(1, r));
        }
        self.ym_out.drain(..n.min(self.ym_out.len()));
        self.psg_out.drain(..n.min(self.psg_out.len()));
        self.trim_pending();
    }

    /// Bounds the stream that runs ahead of the other (keeps only the newest frames),
    /// so the backlog (and the state size) never grows without limit.
    fn trim_pending(&mut self) {
        keep_newest(&mut self.ym_out, MAX_PENDING);
        keep_newest(&mut self.psg_out, MAX_PENDING);
    }

    fn lowpass(&mut self, ch: usize, x: i64) -> i16 {
        let y = self.filter[ch];
        let y = y + (((x - y) * LOWPASS_NUM) >> 6);
        self.filter[ch] = y;
        y.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
    }
}
