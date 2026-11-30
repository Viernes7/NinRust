//! Cartridge ROM, header and SRAM.

mod header;
mod smd;
mod sram;
mod state;

#[cfg(test)]
mod tests_cart;
#[cfg(test)]
mod tests_roms;

pub use header::{MdHeader, RamInfo, Regions};
pub use smd::MAX_ROM;
pub use sram::{Sram, SramKind};

use ninrust_core::error::CoreResult;

/// Mega Drive cartridge: ROM (mirrored up to 4 MiB), optional SRAM.
#[derive(Debug, Clone)]
pub struct Cartridge {
    rom: Vec<u8>,
    mask: usize,
    header: MdHeader,
    sram: Option<Sram>,
    sram_control: u8,
}

impl Cartridge {
    /// Builds a cartridge from a `.gen`/`.bin`/`.md` image (SMD dumps are converted).
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        let mut rom = smd::normalize(rom)?;
        let header = MdHeader::parse(&rom)?;
        let len = rom.len();
        let sram = header.ram.and_then(|i| Sram::from_header(&i, len));
        let padded = len.next_power_of_two();
        rom.resize(padded, 0xFF);
        Ok(Self {
            mask: padded - 1,
            rom,
            header,
            sram,
            sram_control: 0,
        })
    }

    /// Parsed header.
    pub fn header(&self) -> &MdHeader {
        &self.header
    }

    /// Declared regions.
    pub fn region_codes(&self) -> Regions {
        self.header.region_codes()
    }

    fn sram_visible(&self) -> Option<&Sram> {
        self.sram
            .as_ref()
            .filter(|s| !s.switched || self.sram_control & 1 != 0)
    }

    /// Reads a byte from 0x000000-0x3FFFFF.
    pub fn read8(&self, addr: u32) -> u8 {
        let addr = addr & 0x3F_FFFF;
        if let Some(s) = self.sram_visible()
            && s.covers(addr)
        {
            return s.read8(addr);
        }
        self.rom[addr as usize & self.mask]
    }

    /// Reads a big-endian word (address is forced even).
    pub fn read16(&self, addr: u32) -> u16 {
        let a = addr & !1;
        u16::from_be_bytes([self.read8(a), self.read8(a | 1)])
    }

    /// Writes a byte; only SRAM is writable.
    pub fn write8(&mut self, addr: u32, value: u8) {
        let addr = addr & 0x3F_FFFF;
        let ctl = self.sram_control;
        if let Some(s) = &mut self.sram
            && s.covers(addr)
            && (!s.switched || (ctl & 1 != 0 && ctl & 2 == 0))
        {
            s.write8(addr, value);
        }
    }

    /// Writes a word (address is forced even).
    pub fn write16(&mut self, addr: u32, value: u16) {
        let a = addr & !1;
        self.write8(a, (value >> 8) as u8);
        self.write8(a | 1, value as u8);
    }

    /// Writes `$A130F1`: bit 0 maps the SRAM over the ROM, bit 1 write-protects it.
    pub fn write_sram_control(&mut self, value: u8) {
        self.sram_control = value;
    }

    /// Current `$A130F1` value.
    pub fn sram_control(&self) -> u8 {
        self.sram_control
    }

    /// Battery-backed RAM contents to persist, if any.
    pub fn battery_ram(&self) -> Option<&[u8]> {
        self.sram
            .as_ref()
            .filter(|s| s.battery)
            .map(|s| s.data.as_slice())
    }

    /// Loads persisted battery RAM (extra or missing bytes are ignored).
    pub fn load_battery_ram(&mut self, data: &[u8]) {
        if let Some(s) = self.sram.as_mut().filter(|s| s.battery) {
            let n = s.data.len().min(data.len());
            s.data[..n].copy_from_slice(&data[..n]);
            s.dirty = false;
        }
    }

    /// Returns whether battery RAM changed since the last call, and clears the flag.
    pub fn take_dirty(&mut self) -> bool {
        match self.sram.as_mut().filter(|s| s.battery) {
            Some(s) => std::mem::take(&mut s.dirty),
            None => false,
        }
    }
}
