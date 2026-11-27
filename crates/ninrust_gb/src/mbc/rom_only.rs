//! ROM-only cartridges (types 0x00, 0x08, 0x09).

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Flat 32 KiB ROM with optional always-enabled 8 KiB RAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomOnly {
    has_ram: bool,
}

impl RomOnly {
    /// Creates the mapper; `has_ram` is true for types 0x08/0x09.
    pub fn new(has_ram: bool) -> Self {
        Self { has_ram }
    }

    /// Physical ROM offset for `addr`.
    pub fn rom_offset(&self, addr: u16) -> usize {
        usize::from(addr & 0x7FFF)
    }

    /// Physical RAM offset for `addr`, or `None` without RAM.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        self.has_ram
            .then(|| usize::from(addr.wrapping_sub(0xA000) & 0x1FFF))
    }

    /// Whether RAM is accessible.
    pub fn ram_enabled(&self) -> bool {
        self.has_ram
    }

    /// Saves registers (none).
    pub fn save_state(&self, _w: &mut StateWriter) {}

    /// Loads registers (none).
    pub fn load_state(&mut self, _r: &mut StateReader) -> CoreResult<()> {
        Ok(())
    }
}
