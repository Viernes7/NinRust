//! Linear-interpolation resampler for interleaved stereo i32 samples.

/// Fixed-point (32.32) phase accumulator resampler.
#[derive(Debug, Clone)]
pub struct Resampler {
    /// Input samples consumed per output sample, 32.32 fixed point.
    step: u64,
    /// Current read position (32.32) relative to `queue[0]`.
    pos: u64,
    /// Pending input frames (left, right).
    queue: Vec<(i32, i32)>,
    /// Whether any input was ever pushed.
    active: bool,
}

impl Resampler {
    /// Builds a resampler for an input rate of `mclk / divider` Hz.
    pub fn new(mclk: u32, divider: u32, out_rate: u32) -> Self {
        let den = u64::from(divider) * u64::from(out_rate.max(1));
        Self {
            step: (u64::from(mclk) << 32) / den.max(1),
            pos: 0,
            queue: Vec::new(),
            active: false,
        }
    }

    /// Whether the source ever delivered samples.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Drops all pending data and resets the phase.
    pub fn reset(&mut self) {
        self.pos = 0;
        self.queue.clear();
        self.active = false;
    }

    /// Queues interleaved stereo input samples.
    pub fn push(&mut self, input: &[i32]) {
        for pair in input.chunks_exact(2) {
            self.queue.push((pair[0], pair[1]));
        }
        if !input.is_empty() {
            self.active = true;
        }
    }

    /// Produces resampled frames into `out`, consuming input.
    pub fn produce(&mut self, out: &mut Vec<(i32, i32)>) {
        loop {
            let idx = (self.pos >> 32) as usize;
            if idx + 1 >= self.queue.len() {
                break;
            }
            let frac = i64::from((self.pos & 0xFFFF_FFFF) as u32 >> 16);
            let (a, b) = (self.queue[idx], self.queue[idx + 1]);
            let lerp = |x: i32, y: i32| -> i32 {
                (i64::from(x) + (((i64::from(y) - i64::from(x)) * frac) >> 16)) as i32
            };
            out.push((lerp(a.0, b.0), lerp(a.1, b.1)));
            self.pos = self.pos.wrapping_add(self.step);
        }
        let used = ((self.pos >> 32) as usize).min(self.queue.len());
        self.queue.drain(..used);
        self.pos -= (used as u64) << 32;
    }
}
