//! Linear-interpolation resampler for interleaved stereo i32 samples.

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Most input frames a resampler keeps queued. The host drains every frame, so a
/// real queue holds a handful of frames; the cap only bounds memory when nobody
/// drains (the oldest frames are dropped).
const MAX_QUEUE: usize = 1 << 16;
/// Most mixed-but-unplayed frames kept per stream (a stream that runs faster than
/// the other would otherwise lag further behind forever).
pub const MAX_PENDING: usize = 1024;
/// Sanity bound on a serialised list length (the data length check does the rest).
const MAX_STORED: usize = 1 << 24;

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
        self.trim_queue();
    }

    /// Drops the oldest queued frames beyond [`MAX_QUEUE`], keeping the phase.
    fn trim_queue(&mut self) {
        let excess = self.queue.len().saturating_sub(MAX_QUEUE);
        if excess > 0 {
            self.queue.drain(..excess);
            self.pos = self.pos.saturating_sub((excess as u64) << 32);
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

    /// Serialises the phase, the pending input and the activity flag.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u64(self.pos);
        w.write_bool(self.active);
        write_pairs(w, &self.queue);
    }

    /// Restores the state written by [`Resampler::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let pos = r.read_u64()?;
        self.active = r.read_bool()?;
        self.queue = read_pairs(r)?;
        // The position may legitimately run ahead of the queue (the PSG step is
        // larger than one input frame); only reject absurd values.
        self.pos = pos.min((MAX_QUEUE as u64) << 32);
        self.trim_queue();
        Ok(())
    }
}

/// Writes a length-prefixed list of stereo frames.
pub fn write_pairs(w: &mut StateWriter, v: &[(i32, i32)]) {
    w.write_u32(u32::try_from(v.len()).unwrap_or(u32::MAX));
    for &(l, r) in v {
        w.write_i32(l);
        w.write_i32(r);
    }
}

/// Reads a list written by [`write_pairs`], rejecting absurd lengths.
pub fn read_pairs(r: &mut StateReader) -> CoreResult<Vec<(i32, i32)>> {
    let len = r.read_u32()? as usize;
    if len > MAX_STORED || len.saturating_mul(8) > r.remaining() {
        return Err(ninrust_core::CoreError::StateCorrupted(
            "Audio queue length is invalid.".to_string(),
        ));
    }
    let mut v = Vec::with_capacity(len);
    for _ in 0..len {
        v.push((r.read_i32()?, r.read_i32()?));
    }
    Ok(v)
}

/// Keeps only the newest `max` frames of `v`.
pub fn keep_newest(v: &mut Vec<(i32, i32)>, max: usize) {
    let excess = v.len().saturating_sub(max);
    if excess > 0 {
        v.drain(..excess);
    }
}
