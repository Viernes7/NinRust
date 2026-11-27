//! Memory bank controllers (ROM only, MBC1, MBC2). Bank-register state only;
//! the cartridge owns ROM/RAM storage and applies the modulo to offsets.
//! MBC3/MBC5 arrive in F5 as new [`Mbc`] variants.

pub mod mbc1;
pub mod mbc2;
pub mod rom_only;

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

pub use mbc1::Mbc1;
pub use mbc2::Mbc2;
pub use rom_only::RomOnly;

/// A memory bank controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mbc {
    /// No controller.
    RomOnly(RomOnly),
    /// MBC1.
    Mbc1(Mbc1),
    /// MBC2.
    Mbc2(Mbc2),
}

impl Mbc {
    /// Physical ROM offset for `addr` in 0x0000-0x7FFF (caller applies `% rom.len()`).
    pub fn rom_offset(&self, addr: u16) -> usize {
        match self {
            Mbc::RomOnly(m) => m.rom_offset(addr),
            Mbc::Mbc1(m) => m.rom_offset(addr),
            Mbc::Mbc2(m) => m.rom_offset(addr),
        }
    }

    /// Physical RAM offset for `addr` in 0xA000-0xBFFF, `None` when disabled/absent.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        match self {
            Mbc::RomOnly(m) => m.ram_offset(addr),
            Mbc::Mbc1(m) => m.ram_offset(addr),
            Mbc::Mbc2(m) => m.ram_offset(addr),
        }
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match self {
            Mbc::RomOnly(_) => {}
            Mbc::Mbc1(m) => m.write_register(addr, value),
            Mbc::Mbc2(m) => m.write_register(addr, value),
        }
    }

    /// Whether external RAM is currently enabled.
    pub fn ram_enabled(&self) -> bool {
        match self {
            Mbc::RomOnly(m) => m.ram_enabled(),
            Mbc::Mbc1(m) => m.ram_enabled(),
            Mbc::Mbc2(m) => m.ram_enabled(),
        }
    }

    /// Serialises the bank registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        match self {
            Mbc::RomOnly(m) => m.save_state(w),
            Mbc::Mbc1(m) => m.save_state(w),
            Mbc::Mbc2(m) => m.save_state(w),
        }
    }

    /// Restores the bank registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        match self {
            Mbc::RomOnly(m) => m.load_state(r),
            Mbc::Mbc1(m) => m.load_state(r),
            Mbc::Mbc2(m) => m.load_state(r),
        }
    }
}
