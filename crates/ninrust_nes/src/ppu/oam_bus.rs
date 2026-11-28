//! What a $2004 read returns while the PPU is rendering a visible line.
//!
//! During rendering the OAM data bus carries whatever the sprite pipeline is
//! accessing at that dot (NESdev wiki, "PPU sprite evaluation"). Micro Machines
//! polls $2004 in the dots around the end of the line to synchronise its
//! mid-frame scroll writes, so the value must follow the pipeline:
//!
//! - dots 1-64: secondary OAM is being cleared, the bus reads $FF;
//! - dots 65-256: sprite evaluation reads primary OAM (one read per two dots);
//! - dots 257-320: sprite fetches read secondary OAM, 8 dots per slot (Y, tile,
//!   attributes, X, then X four more times);
//! - dots 321-340 and 0: the first byte of secondary OAM.

use super::{DOTS_PER_LINE, Ppu};

/// Attribute bytes have no storage for bits 2-4: they always read back as 0.
const ATTR_MASK: u8 = 0xE3;

/// Dots between a pipeline access and the moment a CPU read of $2004 sees it.
/// The CPU samples the bus late in its cycle and the value passes through the
/// OAMDATA read latch. Empirical: with this delay Micro Machines' $2004
/// line-sync loops (title screen logo split) land their mid-frame write inside
/// HBLANK instead of a few dots into the visible line.
pub(super) const READ_DELAY_DOTS: u16 = 3;

impl Ppu {
    /// The OAM data bus value seen by a CPU read at the current dot of a
    /// visible line.
    pub(super) fn oam_data_bus(&self) -> u8 {
        let dot = (self.dot + DOTS_PER_LINE - READ_DELAY_DOTS) % DOTS_PER_LINE;
        match dot {
            1..=64 => 0xFF,
            65..=256 => self.evaluation_read(usize::from((dot - 65) >> 1)),
            257..=320 => {
                let rel = dot - 257;
                let slot = usize::from(rel >> 3);
                let byte = usize::from(rel & 7).min(3);
                self.secondary_byte(slot * 4 + byte)
            }
            _ => self.secondary_byte(0),
        }
    }

    fn secondary_byte(&self, index: usize) -> u8 {
        let value = self.sec_oam[index & 31];
        if index & 3 == 2 {
            value & ATTR_MASK
        } else {
            value
        }
    }

    /// Value read from primary OAM by evaluation read number `step` (0-based),
    /// replaying the evaluation including the overflow-search bug.
    fn evaluation_read(&self, step: usize) -> u8 {
        let height = self.sprite_height();
        let line = self.scanline;
        let in_range = |y: u8| line.wrapping_sub(u16::from(y)) < height;
        let mut n = 0usize;
        let mut m = 0usize;
        let mut copy_left = 0u8;
        let mut found = 0u8;
        let mut value = 0xFF;
        for _ in 0..=step {
            let index = if copy_left > 0 {
                n * 4 + usize::from(4 - copy_left)
            } else {
                n * 4 + m
            };
            value = self.oam[index & 0xFF];
            if copy_left > 0 {
                copy_left -= 1;
                if copy_left == 0 {
                    n += 1;
                    m = 0;
                }
            } else if in_range(value) {
                found = (found + 1).min(8);
                // Bytes 1-3 of the sprite are read next.
                copy_left = 3;
            } else {
                n += 1;
                if found >= 8 {
                    m = (m + 1) & 3;
                }
            }
            n &= 63;
        }
        value
    }
}
