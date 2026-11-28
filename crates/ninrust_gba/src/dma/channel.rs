//! State and register layout of one DMA channel.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// One DMA channel: programmed registers plus internal latches.
#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub(super) sad: u32,
    pub(super) dad: u32,
    pub(super) count: u16,
    pub(super) ctrl: u16,
    pub(super) src: u32,
    pub(super) dst: u32,
    pub(super) remaining: u32,
    pub(super) pending: bool,
}

impl Channel {
    pub(super) fn enabled(&self) -> bool {
        self.ctrl & 0x8000 != 0
    }

    /// 0 immediate, 1 VBlank, 2 HBlank, 3 special.
    pub(super) fn timing(&self) -> u16 {
        (self.ctrl >> 12) & 3
    }

    pub(super) fn dst_ctrl(&self) -> u16 {
        (self.ctrl >> 5) & 3
    }

    pub(super) fn src_ctrl(&self) -> u16 {
        (self.ctrl >> 7) & 3
    }

    pub(super) fn repeat(&self) -> bool {
        self.ctrl & 0x200 != 0
    }

    pub(super) fn word(&self) -> bool {
        self.ctrl & 0x400 != 0
    }

    pub(super) fn irq_enabled(&self) -> bool {
        self.ctrl & 0x4000 != 0
    }

    pub(super) fn latch_count(&self, idx: usize) -> u32 {
        let max: u32 = if idx == 3 { 0x10000 } else { 0x4000 };
        let c = u32::from(self.count) & (max - 1);
        if c == 0 { max } else { c }
    }

    /// Latches source, destination and count (enable 0 -> 1).
    pub(super) fn latch(&mut self, idx: usize) {
        self.src = self.sad;
        self.dst = self.dad;
        self.remaining = self.latch_count(idx);
        self.pending = self.timing() == 0;
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_u32(self.sad);
        w.write_u32(self.dad);
        w.write_u16(self.count);
        w.write_u16(self.ctrl);
        w.write_u32(self.src);
        w.write_u32(self.dst);
        w.write_u32(self.remaining);
        w.write_bool(self.pending);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.sad = r.read_u32()? & 0x0FFF_FFFF;
        self.dad = r.read_u32()? & 0x0FFF_FFFF;
        self.count = r.read_u16()?;
        self.ctrl = r.read_u16()?;
        self.src = r.read_u32()?;
        self.dst = r.read_u32()?;
        self.remaining = r.read_u32()?;
        self.pending = r.read_bool()?;
        Ok(())
    }
}
