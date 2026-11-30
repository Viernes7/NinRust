//! Sega standard bank mapper ("SSF2" mapper) for ROMs larger than 4 MiB.
//!
//! The 68000 sees only 4 MiB of cartridge space. Registers at `$A130F3`, `$A130F5`, ...,
//! `$A130FF` (odd bytes) each select which 512 KiB page of the ROM is visible in one
//! 512 KiB window of `$080000-$3FFFFF`: register `n` (1..=7) controls
//! `$080000 + (n - 1) * $80000`. `$000000-$07FFFF` always shows page 0. After reset
//! every register holds its own number, so the ROM is seen linearly.

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Size of one mapped page / window in bytes (512 KiB).
const PAGE_SHIFT: u32 = 19;
/// First register address (`$A130F3`, window 1).
const FIRST_REG: u32 = 0xA1_30F3;
/// Last register address (`$A130FF`, window 7).
const LAST_REG: u32 = 0xA1_30FF;
/// Registers hold a 6-bit page number (64 pages = 32 MiB of ROM space).
const PAGE_MASK: u8 = 0x3F;
/// ROM size above which the mapper is always enabled (the 68000 sees only 4 MiB).
const FLAT_LIMIT: usize = 0x40_0000;

/// Page registers of the Sega mapper. Index 0 is the fixed window and is never written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ssf2Mapper {
    pages: [u8; 8],
}

impl Default for Ssf2Mapper {
    fn default() -> Self {
        Self {
            pages: [0, 1, 2, 3, 4, 5, 6, 7],
        }
    }
}

impl Ssf2Mapper {
    /// True when a cartridge needs the mapper: ROM over 4 MiB, or a known product code
    /// (Super Street Fighter II: `MK-12056` / `T-12056`).
    pub fn needed(rom_len: usize, product_code: &str) -> bool {
        rom_len > FLAT_LIMIT
            || product_code.contains("MK-12056")
            || product_code.contains("T-12056")
    }

    /// Handles a write to `$A130F3-$A130FF`; even addresses and other values are ignored.
    pub fn write_register(&mut self, addr: u32, value: u8) {
        if (FIRST_REG..=LAST_REG).contains(&addr) && addr & 1 == 1 {
            let n = ((addr & 0xE) >> 1) as usize;
            self.pages[n] = value & PAGE_MASK;
        }
    }

    /// Physical ROM offset (before power-of-two masking) for a CPU address below 4 MiB.
    pub fn translate(&self, addr: u32) -> usize {
        let window = (addr >> PAGE_SHIFT) as usize & 7;
        let within = (addr as usize) & ((1 << PAGE_SHIFT) - 1);
        (usize::from(self.pages[window]) << PAGE_SHIFT) | within
    }

    /// Page currently selected for window `n` (0..=7); test and debugging aid.
    pub fn page(&self, n: usize) -> u8 {
        self.pages.get(n).copied().unwrap_or(0)
    }

    /// Appends the seven page registers to a save state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.pages[1..]);
    }

    /// Restores registers written by [`Ssf2Mapper::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let blob = r.read_blob()?;
        if blob.len() != 7 {
            return Err(CoreError::StateMismatch("mapper registers".into()));
        }
        for (slot, &v) in self.pages[1..].iter_mut().zip(blob) {
            *slot = v & PAGE_MASK;
        }
        Ok(())
    }
}
