//! Cartridge ROM, header, SRAM and serial EEPROM.

mod eeprom;
mod eeprom_db;
mod header;
mod mapper;
mod smd;
mod sram;
mod state;

#[cfg(test)]
mod tests_cart;
#[cfg(test)]
mod tests_eeprom;
#[cfg(test)]
mod tests_eeprom_cart;
#[cfg(test)]
mod tests_mapper;
#[cfg(test)]
mod tests_roms;

pub use eeprom::Eeprom;
pub use eeprom_db::{Chip as EepromChip, Layout as EepromLayout};
pub use header::{MdHeader, RamInfo, Regions};
pub use mapper::Ssf2Mapper;
pub use smd::MAX_ROM;
pub use sram::{Sram, SramKind};

use ninrust_core::error::CoreResult;

/// Mega Drive cartridge: ROM (up to 10 MiB), optional SRAM or serial EEPROM and bank mapper.
#[derive(Debug, Clone)]
pub struct Cartridge {
    rom: Vec<u8>,
    mask: usize,
    header: MdHeader,
    sram: Option<Sram>,
    sram_control: u8,
    /// Sega bank mapper, present for ROMs over 4 MiB and known mapper games.
    mapper: Option<Ssf2Mapper>,
    /// Serial EEPROM; when present it replaces the SRAM (decision B4).
    eeprom: Option<Eeprom>,
}

impl Cartridge {
    /// Builds a cartridge from a `.gen`/`.bin`/`.md` image (SMD dumps are converted).
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        let mut rom = smd::normalize(rom)?;
        let header = MdHeader::parse(&rom)?;
        let len = rom.len();
        let eeprom = eeprom_db::detect(&header).map(|(chip, layout)| Eeprom::new(chip, layout));
        let sram = match eeprom {
            Some(_) => None,
            None => header.ram.and_then(|i| Sram::from_header(&i, len)),
        };
        let mapper = Ssf2Mapper::needed(len, &header.product_code).then(Ssf2Mapper::default);
        let padded = len.next_power_of_two();
        rom.resize(padded, 0xFF);
        Ok(Self {
            mask: padded - 1,
            rom,
            header,
            sram,
            sram_control: 0,
            mapper,
            eeprom,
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
        if let Some(e) = self.eeprom.as_ref().filter(|e| e.claims_read(addr)) {
            return e.read_byte();
        }
        if let Some(s) = self.sram_visible()
            && s.covers(addr)
        {
            return s.read8(addr);
        }
        self.rom_byte(addr)
    }

    /// ROM byte for a CPU address below 4 MiB.
    ///
    /// Routing order at `$200000-$3FFFFF` (first match wins). The serial EEPROM
    /// (priority 1, decision B4) and the SRAM are checked by [`Cartridge::read8`]:
    /// 1. serial EEPROM pins (only the addresses of its layout),
    /// 2. SRAM when mapped (checked by the caller),
    /// 3. the mapper page for the 512 KiB window, if the mapper is present,
    /// 4. flat ROM, mirrored with the power-of-two mask.
    fn rom_byte(&self, addr: u32) -> u8 {
        let phys = match &self.mapper {
            Some(m) if addr >= 0x08_0000 => m.translate(addr),
            _ => addr as usize,
        };
        self.rom[phys & self.mask]
    }

    /// Reads a big-endian word (address is forced even).
    pub fn read16(&self, addr: u32) -> u16 {
        let a = addr & !1;
        u16::from_be_bytes([self.read8(a), self.read8(a | 1)])
    }

    /// Writes a byte; only the EEPROM pins and SRAM are writable.
    pub fn write8(&mut self, addr: u32, value: u8) {
        let addr = addr & 0x3F_FFFF;
        if let Some(e) = self.eeprom.as_mut().filter(|e| e.claims_write(addr)) {
            e.write_byte(value);
            return;
        }
        let ctl = self.sram_control;
        if let Some(s) = &mut self.sram
            && s.covers(addr)
            && (!s.switched || (ctl & 1 != 0 && ctl & 2 == 0))
        {
            s.write8(addr, value);
        }
    }

    /// Writes a cartridge register at `$A130F3-$A130FF` (bank mapper); ignored when the
    /// cartridge has no mapper.
    pub fn write_mapper_register(&mut self, addr: u32, value: u8) {
        if let Some(m) = &mut self.mapper {
            m.write_register(addr, value);
        }
    }

    /// The serial EEPROM, if the cartridge has one.
    pub fn eeprom(&self) -> Option<&Eeprom> {
        self.eeprom.as_ref()
    }

    /// The bank mapper, if the cartridge has one.
    pub fn mapper(&self) -> Option<&Ssf2Mapper> {
        self.mapper.as_ref()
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
        if let Some(e) = &self.eeprom {
            return Some(e.data());
        }
        self.sram
            .as_ref()
            .filter(|s| s.battery)
            .map(|s| s.data.as_slice())
    }

    /// Loads persisted battery RAM (extra or missing bytes are ignored).
    pub fn load_battery_ram(&mut self, data: &[u8]) {
        if let Some(e) = &mut self.eeprom {
            e.load_data(data);
        } else if let Some(s) = self.sram.as_mut().filter(|s| s.battery) {
            let n = s.data.len().min(data.len());
            s.data[..n].copy_from_slice(&data[..n]);
            s.dirty = false;
        }
    }

    /// Returns whether battery RAM changed since the last call, and clears the flag.
    pub fn take_dirty(&mut self) -> bool {
        if let Some(e) = &mut self.eeprom {
            return e.take_dirty();
        }
        match self.sram.as_mut().filter(|s| s.battery) {
            Some(s) => std::mem::take(&mut s.dirty),
            None => false,
        }
    }
}
