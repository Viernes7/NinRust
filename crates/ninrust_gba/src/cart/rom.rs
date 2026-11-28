//! ROM storage with the GBA open-bus behaviour past the end of the image.

use ninrust_core::error::{CoreError, CoreResult};

/// Smallest accepted image: the cartridge header.
pub const MIN_ROM_SIZE: usize = 0xC0;
/// Largest cartridge address space (32 MiB).
pub const MAX_ROM_SIZE: usize = 32 * 1024 * 1024;
/// The 0x08/0x0A/0x0C wait-state regions all mirror the same 32 MiB.
const ROM_MASK: u32 = 0x01FF_FFFF;

/// The cartridge ROM image (padded to an even length).
#[derive(Clone)]
pub struct Rom {
    data: Vec<u8>,
}

impl Rom {
    /// Validates the size and copies the image.
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        if rom.is_empty() {
            return Err(CoreError::EmptyRom);
        }
        if rom.len() < MIN_ROM_SIZE {
            return Err(CoreError::RomTooSmall {
                expected: MIN_ROM_SIZE,
                actual: rom.len(),
            });
        }
        if rom.len() > MAX_ROM_SIZE {
            return Err(CoreError::RomTooLarge {
                max: MAX_ROM_SIZE,
                actual: rom.len(),
            });
        }
        let mut data = rom.to_vec();
        if data.len() & 1 == 1 {
            data.push(0);
        }
        Ok(Self { data })
    }

    /// The (padded) image.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Halfword at `addr`; past the end the open bus returns `addr >> 1`.
    pub fn read16(&self, addr: u32) -> u16 {
        let off = (addr & ROM_MASK & !1) as usize;
        match (self.data.get(off), self.data.get(off + 1)) {
            (Some(&lo), Some(&hi)) => u16::from_le_bytes([lo, hi]),
            _ => (off >> 1) as u16,
        }
    }

    /// Word at `addr` (two consecutive halfword reads).
    pub fn read32(&self, addr: u32) -> u32 {
        let lo = u32::from(self.read16(addr));
        let hi = u32::from(self.read16(addr.wrapping_add(2)));
        lo | (hi << 16)
    }

    /// Byte at `addr`.
    pub fn read8(&self, addr: u32) -> u8 {
        (self.read16(addr & !1) >> ((addr & 1) * 8)) as u8
    }
}
