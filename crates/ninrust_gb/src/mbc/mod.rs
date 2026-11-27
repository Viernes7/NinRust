//! Memory bank controllers (ROM only, MBC1, MBC2, MBC3, MBC5). Bank-register
//! state only; the cartridge owns ROM/RAM storage and applies the modulo to
//! offsets. MBC3 also exposes its real-time clock via `read_rtc`/`write_rtc`.

pub mod mbc1;
pub mod mbc2;
pub mod mbc3;
pub mod mbc5;
pub mod rom_only;
pub mod rtc;

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

pub use mbc1::Mbc1;
pub use mbc2::Mbc2;
pub use mbc3::Mbc3;
pub use mbc5::Mbc5;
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
    /// MBC3 (optionally with a real-time clock).
    Mbc3(Mbc3),
    /// MBC5 (optionally with rumble).
    Mbc5(Mbc5),
}

impl Mbc {
    /// Physical ROM offset for `addr` in 0x0000-0x7FFF (caller applies `% rom.len()`).
    pub fn rom_offset(&self, addr: u16) -> usize {
        match self {
            Mbc::RomOnly(m) => m.rom_offset(addr),
            Mbc::Mbc1(m) => m.rom_offset(addr),
            Mbc::Mbc2(m) => m.rom_offset(addr),
            Mbc::Mbc3(m) => m.rom_offset(addr),
            Mbc::Mbc5(m) => m.rom_offset(addr),
        }
    }

    /// Physical RAM offset for `addr` in 0xA000-0xBFFF, `None` when disabled/absent.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        match self {
            Mbc::RomOnly(m) => m.ram_offset(addr),
            Mbc::Mbc1(m) => m.ram_offset(addr),
            Mbc::Mbc2(m) => m.ram_offset(addr),
            Mbc::Mbc3(m) => m.ram_offset(addr),
            Mbc::Mbc5(m) => m.ram_offset(addr),
        }
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match self {
            Mbc::RomOnly(_) => {}
            Mbc::Mbc1(m) => m.write_register(addr, value),
            Mbc::Mbc2(m) => m.write_register(addr, value),
            Mbc::Mbc3(m) => m.write_register(addr, value),
            Mbc::Mbc5(m) => m.write_register(addr, value),
        }
    }

    /// Whether external RAM is currently enabled.
    pub fn ram_enabled(&self) -> bool {
        match self {
            Mbc::RomOnly(m) => m.ram_enabled(),
            Mbc::Mbc1(m) => m.ram_enabled(),
            Mbc::Mbc2(m) => m.ram_enabled(),
            Mbc::Mbc3(m) => m.ram_enabled(),
            Mbc::Mbc5(m) => m.ram_enabled(),
        }
    }

    /// Serialises the bank registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        match self {
            Mbc::RomOnly(m) => m.save_state(w),
            Mbc::Mbc1(m) => m.save_state(w),
            Mbc::Mbc2(m) => m.save_state(w),
            Mbc::Mbc3(m) => m.save_state(w),
            Mbc::Mbc5(m) => m.save_state(w),
        }
    }

    /// Restores the bank registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        match self {
            Mbc::RomOnly(m) => m.load_state(r),
            Mbc::Mbc1(m) => m.load_state(r),
            Mbc::Mbc2(m) => m.load_state(r),
            Mbc::Mbc3(m) => m.load_state(r),
            Mbc::Mbc5(m) => m.load_state(r),
        }
    }

    /// Latched RTC register value when an RTC register is mapped at A000-BFFF.
    pub fn read_rtc(&self) -> Option<u8> {
        match self {
            Mbc::Mbc3(m) => m.read_rtc(),
            _ => None,
        }
    }

    /// Writes the mapped RTC register; returns whether the write was consumed.
    pub fn write_rtc(&mut self, value: u8) -> bool {
        match self {
            Mbc::Mbc3(m) => m.write_rtc(value),
            _ => false,
        }
    }

    /// Advances the RTC by one normal-speed M-cycle (no-op without a clock).
    #[inline]
    pub fn tick_rtc(&mut self) {
        if let Mbc::Mbc3(m) = self {
            m.tick_rtc();
        }
    }
}
