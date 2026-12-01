//! The DMA controller: eight channels, general-purpose DMA and HDMA enable.

use super::DmaBus;
use super::channel::Channel;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// MCLK charged once per general-purpose DMA run.
const GDMA_HEADER: u32 = 16;
/// MCLK charged per channel and per byte.
pub(super) const PER_CHANNEL: u32 = 8;
pub(super) const PER_BYTE: u32 = 8;

/// DMA controller (`$4300-$437F`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dma {
    pub(super) ch: [Channel; 8],
    pub(super) hdma_enable: u8,
}

impl Dma {
    /// Creates a controller with all registers zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a channel register (`$4300-$437F`).
    pub fn read_reg(&self, addr: u16) -> u8 {
        self.ch[usize::from((addr >> 4) & 7)].read((addr & 15) as u8)
    }

    /// Writes a channel register (`$4300-$437F`).
    pub fn write_reg(&mut self, addr: u16, value: u8) {
        self.ch[usize::from((addr >> 4) & 7)].write((addr & 15) as u8, value);
    }

    /// Sets the HDMA channel mask (`$420C`).
    pub fn set_hdma_enable(&mut self, mask: u8) {
        self.hdma_enable = mask;
    }

    /// Runs general-purpose DMA for the channels in `channels`, in order 0-7.
    ///
    /// Returns the MCLK the CPU is stalled: 16 + 8 per channel + 8 per byte.
    pub fn run_gdma(&mut self, channels: u8, bus: &mut dyn DmaBus) -> u32 {
        if channels == 0 {
            return 0;
        }
        let mut mclk = GDMA_HEADER;
        for i in 0..8 {
            if channels & (1 << i) != 0 {
                mclk += PER_CHANNEL + PER_BYTE * Self::run_channel(&mut self.ch[i], bus);
            }
        }
        mclk
    }

    /// Transfers one channel completely; returns the byte count.
    fn run_channel(c: &mut Channel, bus: &mut dyn DmaBus) -> u32 {
        let pat = c.pattern();
        let total: u32 = if c.das == 0 {
            0x10000
        } else {
            u32::from(c.das)
        };
        for i in 0..total as usize {
            let a = (u32::from(c.a1b) << 16) | u32::from(c.a1t);
            c.transfer(bus, a, c.bbad.wrapping_add(pat[i % pat.len()]));
            match (c.ctrl >> 3) & 3 {
                0 => c.a1t = c.a1t.wrapping_add(1),
                2 => c.a1t = c.a1t.wrapping_sub(1),
                _ => {}
            }
        }
        c.das = 0;
        total
    }

    /// Serializes the controller.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.hdma_enable);
        for c in &self.ch {
            c.save(w);
        }
    }

    /// Restores the controller.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.hdma_enable = r.read_u8()?;
        for c in &mut self.ch {
            c.load(r)?;
        }
        Ok(())
    }
}
