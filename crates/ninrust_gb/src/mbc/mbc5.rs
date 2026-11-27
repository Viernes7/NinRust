//! MBC5 bank registers (optional rumble motor bit).

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// MBC5 register state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mbc5 {
    ram_enabled: bool,
    rom_bank: u16,
    ram_bank: u8,
    has_ram: bool,
    rumble: bool,
}

impl Mbc5 {
    /// Creates the mapper; `rumble` makes bit 3 of the RAM bank register the motor.
    pub fn new(ram_size: usize, rumble: bool) -> Self {
        Self {
            ram_enabled: false,
            rom_bank: 1,
            ram_bank: 0,
            has_ram: ram_size > 0,
            rumble,
        }
    }

    /// Physical ROM offset for `addr` (bank 0 is selectable at 0x4000).
    pub fn rom_offset(&self, addr: u16) -> usize {
        let bank = if addr < 0x4000 {
            0
        } else {
            usize::from(self.rom_bank)
        };
        bank * 0x4000 + usize::from(addr & 0x3FFF)
    }

    /// Physical RAM offset for `addr`, or `None` when disabled/absent.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        if !self.ram_enabled || !self.has_ram {
            return None;
        }
        Some(usize::from(self.ram_bank) * 0x2000 + usize::from(addr.wrapping_sub(0xA000) & 0x1FFF))
    }

    /// Whether RAM is enabled.
    pub fn ram_enabled(&self) -> bool {
        self.ram_enabled
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram_enabled = value == 0x0A,
            0x2000..=0x2FFF => self.rom_bank = (self.rom_bank & 0x100) | u16::from(value),
            0x3000..=0x3FFF => {
                self.rom_bank = (self.rom_bank & 0xFF) | (u16::from(value & 1) << 8);
            }
            0x4000..=0x5FFF => {
                self.ram_bank = if self.rumble {
                    value & 0x07
                } else {
                    value & 0x0F
                };
            }
            _ => {}
        }
    }

    /// Serialises the registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.ram_enabled);
        w.write_u16(self.rom_bank);
        w.write_u8(self.ram_bank);
    }

    /// Restores the registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ram_enabled = r.read_bool()?;
        self.rom_bank = r.read_u16()? & 0x1FF;
        self.ram_bank = r.read_u8()? & 0x0F;
        Ok(())
    }
}
