//! Cycle-exact point-sampling resampler (integer only).
//!
//! The mixed value is sampled (not averaged) at each output instant. A fractional
//! accumulator in units of `1 / CPU_CLOCK` guarantees exactly
//! `round(sample_rate * cycles / CPU_CLOCK)` frames over any number of cycles.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// GBA master clock in Hz.
pub const CPU_CLOCK: u64 = 16_777_216;
/// Upper bound of buffered i16 values when the frontend never drains.
const MAX_BUFFERED: usize = 1 << 18;

/// Resampler and output buffer.
pub(super) struct Resampler {
    rate: u32,
    acc: u64,
    buf: Vec<i16>,
}

impl Resampler {
    pub(super) fn new(rate: u32) -> Self {
        Self {
            rate: rate.max(1),
            acc: CPU_CLOCK / 2,
            buf: Vec::new(),
        }
    }

    pub(super) fn rate(&self) -> u32 {
        self.rate
    }

    /// Cycles until the next frame is due (at least 1).
    pub(super) fn cycles_until_frame(&self) -> u32 {
        let need = CPU_CLOCK - self.acc;
        let rate = u64::from(self.rate);
        need.div_ceil(rate).clamp(1, u64::from(u32::MAX)) as u32
    }

    /// Accounts for `cycles`; returns how many frames are due now.
    pub(super) fn advance(&mut self, cycles: u32) -> u32 {
        self.acc += u64::from(cycles) * u64::from(self.rate);
        let n = self.acc / CPU_CLOCK;
        self.acc %= CPU_CLOCK;
        n as u32
    }

    /// Appends `n` copies of the frame.
    pub(super) fn push(&mut self, frame: (i16, i16), n: u32) {
        for _ in 0..n {
            if self.buf.len() < MAX_BUFFERED {
                self.buf.extend_from_slice(&[frame.0, frame.1]);
            }
        }
    }

    pub(super) fn drain(&mut self, out: &mut Vec<i16>) {
        out.append(&mut self.buf);
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_u32(self.rate);
        w.write_u64(self.acc);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let rate = r.read_u32()?;
        let acc = r.read_u64()?;
        if rate != self.rate || acc >= CPU_CLOCK {
            return Err(CoreError::StateMismatch(
                "APU sample rate or accumulator invalid".into(),
            ));
        }
        self.acc = acc;
        self.buf.clear();
        Ok(())
    }
}
