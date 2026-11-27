//! MBC2 bank registers (built-in 512x4-bit RAM).

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// MBC2 register state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mbc2 {
    ram_enabled: bool,
    rom_bank: u8,
}

impl Default for Mbc2 {
    fn default() -> Self {
        Self::new()
    }
}

impl Mbc2 {
    /// Creates the mapper with ROM bank 1 selected.
    pub fn new() -> Self {
        Self {
            ram_enabled: false,
            rom_bank: 1,
        }
    }

    /// Physical ROM offset for `addr` (0x0000-0x7FFF).
    pub fn rom_offset(&self, addr: u16) -> usize {
        let bank = if addr < 0x4000 {
            0
        } else {
            usize::from(self.rom_bank)
        };
        bank * 0x4000 + usize::from(addr & 0x3FFF)
    }

    /// Physical RAM offset (mirrored every 512 bytes), or `None` when disabled.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        self.ram_enabled
            .then(|| usize::from(addr.wrapping_sub(0xA000) & 0x1FF))
    }

    /// Whether RAM is enabled.
    pub fn ram_enabled(&self) -> bool {
        self.ram_enabled
    }

    /// Handles a write to 0x0000-0x7FFF (only 0x0000-0x3FFF has effect).
    pub fn write_register(&mut self, addr: u16, value: u8) {
        if addr >= 0x4000 {
            return;
        }
        if addr & 0x0100 == 0 {
            self.ram_enabled = value & 0x0F == 0x0A;
        } else {
            let b = value & 0x0F;
            self.rom_bank = if b == 0 { 1 } else { b };
        }
    }

    /// Serialises the registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.ram_enabled);
        w.write_u8(self.rom_bank);
    }

    /// Restores the registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ram_enabled = r.read_bool()?;
        self.rom_bank = r.read_u8()? & 0x0F;
        if self.rom_bank == 0 {
            self.rom_bank = 1;
        }
        Ok(())
    }
}
