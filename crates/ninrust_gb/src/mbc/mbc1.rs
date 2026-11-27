//! MBC1 bank registers. MBC1M multicart wiring is not supported.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// MBC1 register state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mbc1 {
    ram_enabled: bool,
    bank1: u8,
    bank2: u8,
    mode: bool,
    has_ram: bool,
}

impl Mbc1 {
    /// Creates the mapper. `rom_banks` is accepted for symmetry; the caller
    /// applies the modulo against the real ROM length.
    pub fn new(_rom_banks: usize, ram_size: usize) -> Self {
        Self {
            ram_enabled: false,
            bank1: 1,
            bank2: 0,
            mode: false,
            has_ram: ram_size > 0,
        }
    }

    /// Physical ROM offset for `addr` (0x0000-0x7FFF).
    pub fn rom_offset(&self, addr: u16) -> usize {
        let bank = if addr < 0x4000 {
            if self.mode {
                usize::from(self.bank2) << 5
            } else {
                0
            }
        } else {
            usize::from(self.bank2) << 5 | usize::from(self.bank1)
        };
        bank * 0x4000 + usize::from(addr & 0x3FFF)
    }

    /// Physical RAM offset for `addr`, or `None` when disabled/absent.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        if !self.ram_enabled || !self.has_ram {
            return None;
        }
        let bank = if self.mode {
            usize::from(self.bank2)
        } else {
            0
        };
        Some(bank * 0x2000 + usize::from(addr.wrapping_sub(0xA000) & 0x1FFF))
    }

    /// Whether RAM is enabled.
    pub fn ram_enabled(&self) -> bool {
        self.ram_enabled
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram_enabled = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => {
                let b = value & 0x1F;
                self.bank1 = if b == 0 { 1 } else { b };
            }
            0x4000..=0x5FFF => self.bank2 = value & 0x03,
            0x6000..=0x7FFF => self.mode = value & 1 != 0,
            _ => {}
        }
    }

    /// Serialises the registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.ram_enabled);
        w.write_u8(self.bank1);
        w.write_u8(self.bank2);
        w.write_bool(self.mode);
    }

    /// Restores the registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ram_enabled = r.read_bool()?;
        self.bank1 = r.read_u8()? & 0x1F;
        if self.bank1 == 0 {
            self.bank1 = 1;
        }
        self.bank2 = r.read_u8()? & 0x03;
        self.mode = r.read_bool()?;
        Ok(())
    }
}
