//! DMA controller: four channels at 0x0B0 + 12 * n.

pub mod bus;
mod channel;
mod state;
mod transfer;

#[cfg(test)]
mod tests_dma;

pub use bus::DmaBus;
use channel::Channel;

/// The four DMA channels plus the shared open-bus latch.
#[derive(Clone, Debug, Default)]
pub struct Dma {
    channels: [Channel; 4],
    latch: u32,
}

impl Dma {
    /// Creates idle channels.
    pub fn new() -> Self {
        Self::default()
    }

    /// True when some channel waits to run.
    pub fn pending(&self) -> bool {
        self.channels.iter().any(|c| c.pending)
    }

    fn trigger(&mut self, timing: u16) {
        for c in &mut self.channels {
            if c.enabled() && c.timing() == timing {
                c.pending = true;
            }
        }
    }

    /// VBlank started.
    pub fn on_vblank(&mut self) {
        self.trigger(1);
    }

    /// HBlank started on a visible line.
    pub fn on_hblank(&mut self) {
        self.trigger(2);
    }

    /// A sound FIFO wants data: DMA1 (FIFO A, 0x040000A0) / DMA2 (FIFO B, 0x040000A4).
    pub fn on_fifo_request(&mut self, fifo_a: bool, fifo_b: bool) {
        for (idx, want, addr) in [(1, fifo_a, 0x0400_00A0), (2, fifo_b, 0x0400_00A4)] {
            let c = &mut self.channels[idx];
            if want && c.enabled() && c.timing() == 3 && c.dad & !3 == addr {
                c.pending = true;
            }
        }
    }

    /// Reads a halfword register; only CNT_H is readable.
    pub fn read_io16(&self, offset: u32) -> u16 {
        let rel = (offset & !1).wrapping_sub(0xB0);
        if rel < 48 && rel % 12 == 10 {
            let n = (rel / 12) as usize;
            let mask = if n == 3 { 0xFFE0 } else { 0xF7E0 };
            return self.channels[n].ctrl & mask;
        }
        0
    }

    /// Reads a byte register.
    pub fn read_io8(&self, offset: u32) -> u8 {
        let v = self.read_io16(offset);
        if offset & 1 == 0 {
            v as u8
        } else {
            (v >> 8) as u8
        }
    }

    fn raw16(&self, rel: u32) -> u16 {
        let c = &self.channels[(rel / 12) as usize];
        match rel % 12 {
            0 => c.sad as u16,
            2 => (c.sad >> 16) as u16,
            4 => c.dad as u16,
            6 => (c.dad >> 16) as u16,
            8 => c.count,
            _ => c.ctrl,
        }
    }

    /// Writes a halfword register.
    pub fn write_io16(&mut self, offset: u32, value: u16) {
        let rel = (offset & !1).wrapping_sub(0xB0);
        if rel >= 48 {
            return;
        }
        let n = (rel / 12) as usize;
        let sad_mask = if n == 0 { 0x07FF_FFFF } else { 0x0FFF_FFFF };
        let dad_mask = if n == 3 { 0x0FFF_FFFF } else { 0x07FF_FFFF };
        let v = u32::from(value);
        let c = &mut self.channels[n];
        match rel % 12 {
            0 => c.sad = (c.sad & 0xFFFF_0000) | v,
            2 => c.sad = ((c.sad & 0xFFFF) | (v << 16)) & sad_mask,
            4 => c.dad = (c.dad & 0xFFFF_0000) | v,
            6 => c.dad = ((c.dad & 0xFFFF) | (v << 16)) & dad_mask,
            8 => c.count = value,
            _ => {
                let was = c.enabled();
                c.ctrl = value & if n == 3 { 0xFFE0 } else { 0xF7E0 };
                if !c.enabled() {
                    c.pending = false;
                } else if !was {
                    c.latch(n);
                }
            }
        }
    }

    /// Writes a byte register (merged into the halfword).
    pub fn write_io8(&mut self, offset: u32, value: u8) {
        let base = offset & !1;
        let rel = base.wrapping_sub(0xB0);
        if rel >= 48 {
            return;
        }
        let shift = (offset & 1) * 8;
        let cur = self.raw16(rel);
        self.write_io16(base, (cur & !(0xFF << shift)) | (u16::from(value) << shift));
    }
}
