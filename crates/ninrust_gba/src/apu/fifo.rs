//! Direct Sound FIFO (32 bytes of signed 8-bit samples).

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Capacity in bytes.
pub(super) const CAPACITY: usize = 32;
/// A DMA refill is requested when this many bytes or fewer remain.
pub(super) const REFILL_THRESHOLD: usize = 16;

/// One Direct Sound FIFO plus its current output sample.
pub(super) struct Fifo {
    buf: [i8; CAPACITY],
    head: usize,
    len: usize,
    sample: i8,
}

impl Fifo {
    pub(super) fn new() -> Self {
        Self {
            buf: [0; CAPACITY],
            head: 0,
            len: 0,
            sample: 0,
        }
    }

    /// Bytes currently queued.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Current output sample.
    pub(super) fn sample(&self) -> i8 {
        self.sample
    }

    /// Queues a byte; ignored when the FIFO is full.
    pub(super) fn push(&mut self, v: u8) {
        if self.len < CAPACITY {
            self.buf[(self.head + self.len) % CAPACITY] = v as i8;
            self.len += 1;
        }
    }

    /// Timer overflow: moves the next byte to the output (the last sample is held when
    /// empty). Returns true when the FIFO now wants a DMA refill.
    pub(super) fn pop(&mut self) -> bool {
        if self.len > 0 {
            self.sample = self.buf[self.head];
            self.head = (self.head + 1) % CAPACITY;
            self.len -= 1;
        }
        self.len <= REFILL_THRESHOLD
    }

    /// FIFO reset: empties the queue and silences the output.
    pub(super) fn clear(&mut self) {
        *self = Self::new();
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        for i in 0..CAPACITY {
            w.write_u8(self.buf[(self.head + i) % CAPACITY] as u8);
        }
        w.write_u8(self.len as u8);
        w.write_u8(self.sample as u8);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let mut raw = [0u8; CAPACITY];
        r.read_into(&mut raw)?;
        for (dst, src) in self.buf.iter_mut().zip(raw) {
            *dst = src as i8;
        }
        self.head = 0;
        self.len = usize::from(r.read_u8()?).min(CAPACITY);
        self.sample = r.read_u8()? as i8;
        Ok(())
    }
}
