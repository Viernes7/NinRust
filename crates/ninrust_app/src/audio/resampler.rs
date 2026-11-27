//! Linear-interpolation resampler for interleaved stereo audio.

use ninrust_core::sample_to_f32;

/// Streaming stereo resampler; chunk boundaries are seamless.
#[derive(Debug, Clone)]
pub struct Resampler {
    /// Source frames advanced per output frame.
    step: f64,
    /// Position relative to `prev`, in source frames.
    pos: f64,
    /// Last frame of the previous chunk.
    prev: [f32; 2],
    passthrough: bool,
}

impl Resampler {
    /// Creates a resampler from `src_rate` to `dst_rate` (zero rates act as equal).
    pub fn new(src_rate: u32, dst_rate: u32) -> Self {
        let passthrough = src_rate == dst_rate || src_rate == 0 || dst_rate == 0;
        let step = if passthrough {
            1.0
        } else {
            f64::from(src_rate) / f64::from(dst_rate)
        };
        Self {
            step,
            pos: 0.0,
            prev: [0.0; 2],
            passthrough,
        }
    }

    /// Resamples stereo `input` and appends f32 samples to `out`.
    pub fn process(&mut self, input: &[i16], out: &mut Vec<f32>) {
        if self.passthrough {
            out.extend(input.iter().copied().map(sample_to_f32));
            return;
        }
        let frames: Vec<[f32; 2]> = input
            .chunks_exact(2)
            .map(|c| [sample_to_f32(c[0]), sample_to_f32(c[1])])
            .collect();
        let count = frames.len();
        if count == 0 {
            return;
        }
        let limit = count as f64;
        while self.pos < limit {
            let floor = self.pos.floor();
            let frac = (self.pos - floor) as f32;
            let index = floor as usize;
            // Virtual sequence: [prev, frames...]; index 0 is `prev`.
            let a = self.frame_at(&frames, index);
            let b = self.frame_at(&frames, index + 1);
            out.push(a[0] + (b[0] - a[0]) * frac);
            out.push(a[1] + (b[1] - a[1]) * frac);
            self.pos += self.step;
        }
        self.pos -= limit;
        if let Some(last) = frames.last() {
            self.prev = *last;
        }
    }

    fn frame_at(&self, frames: &[[f32; 2]], index: usize) -> [f32; 2] {
        if index == 0 {
            self.prev
        } else {
            frames.get(index - 1).copied().unwrap_or(self.prev)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(frames: usize) -> Vec<i16> {
        (0..frames * 2)
            .map(|i| ((i * 7) % 20000) as i16 - 10000)
            .collect()
    }

    #[test]
    fn equal_rates_convert_straight() {
        let input = ramp(100);
        let mut out = Vec::new();
        Resampler::new(48000, 48000).process(&input, &mut out);
        assert_eq!(out.len(), input.len());
        for (o, s) in out.iter().zip(&input) {
            assert_eq!(*o, f32::from(*s) / 32768.0);
        }
    }

    #[test]
    fn downsample_count() {
        let mut out = Vec::new();
        Resampler::new(48000, 44100).process(&ramp(4800), &mut out);
        let frames = out.len() / 2;
        assert!((4409..=4411).contains(&frames), "got {frames}");
    }

    #[test]
    fn chunked_matches_single_call() {
        let input = ramp(4800);
        let mut whole = Vec::new();
        Resampler::new(48000, 44100).process(&input, &mut whole);
        let mut parts = Vec::new();
        let mut r = Resampler::new(48000, 44100);
        for chunk in input.chunks(960) {
            r.process(chunk, &mut parts);
        }
        assert!(whole.len().abs_diff(parts.len()) <= 2);
        let n = whole.len().min(parts.len());
        for i in 0..n {
            assert!((whole[i] - parts[i]).abs() < 1e-5);
        }
    }

    #[test]
    fn output_in_range_and_upsampling_works() {
        let input = [i16::MIN, i16::MAX].repeat(500);
        for (src, dst) in [(48000, 44100), (32000, 48000)] {
            let mut out = Vec::new();
            Resampler::new(src, dst).process(&input, &mut out);
            assert!(out.iter().all(|s| (-1.0..=1.0).contains(s)));
            assert!(!out.is_empty());
        }
    }
}
