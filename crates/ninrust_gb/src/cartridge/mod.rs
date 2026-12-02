//! Cartridge: header parsing and memory bank controller wiring.

pub mod header;

use crate::mbc::{Huc1, Mbc, Mbc1, Mbc2, Mbc3, Mbc5, RomOnly};
use header::{CartridgeHeader, MbcKind};
use ninrust_core::InputState;
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Size of the MBC2 built-in RAM in bytes.
const MBC2_RAM_SIZE: usize = 512;

/// A Game Boy cartridge: ROM, optional RAM and its bank controller.
#[derive(Debug, Clone)]
pub struct Cartridge {
    header: CartridgeHeader,
    rom: Box<[u8]>,
    ram: Vec<u8>,
    mbc: Mbc,
    battery: bool,
    ram_dirty: bool,
}

impl Cartridge {
    /// Builds a cartridge from raw ROM bytes.
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        if rom.is_empty() {
            return Err(CoreError::EmptyRom);
        }
        let header = header::parse(rom)?;
        let kind = header.mbc_kind()?;
        let (mbc, ram_len) = match kind {
            MbcKind::RomOnly => {
                let has_ram = matches!(header.cartridge_type, 0x08 | 0x09);
                let len = if has_ram && header.ram_size == 0 {
                    0x2000
                } else {
                    header.ram_size
                };
                (Mbc::RomOnly(RomOnly::new(has_ram && len > 0)), len)
            }
            MbcKind::Mbc1 => (
                Mbc::Mbc1(Mbc1::new(header.rom_size / 0x4000, header.ram_size)),
                header.ram_size,
            ),
            MbcKind::Mbc2 => (Mbc::Mbc2(Mbc2::new()), MBC2_RAM_SIZE),
            MbcKind::Mbc3 => (
                Mbc::Mbc3(Mbc3::new(header.ram_size, header.has_rtc())),
                header.ram_size,
            ),
            MbcKind::Mbc7 => (Mbc::Mbc7(Box::default()), 0),
            MbcKind::Huc1 => (Mbc::Huc1(Huc1::new(header.ram_size)), header.ram_size),
            MbcKind::Mbc5 => (
                Mbc::Mbc5(Mbc5::new(header.ram_size, header.has_rumble())),
                header.ram_size,
            ),
        };
        let battery = header.has_battery();
        Ok(Self {
            header,
            rom: rom.into(),
            ram: vec![0; ram_len],
            mbc,
            battery,
            ram_dirty: false,
        })
    }

    /// Reads ROM at 0x0000-0x7FFF.
    pub fn read_rom(&self, addr: u16) -> u8 {
        let offset = self.mbc.rom_offset(addr);
        match self.rom.len() {
            0 => 0xFF,
            len => self.rom.get(offset % len).copied().unwrap_or(0xFF),
        }
    }

    /// Writes to 0x0000-0x7FFF (bank registers).
    pub fn write_rom(&mut self, addr: u16, value: u8) {
        self.mbc.write_register(addr, value);
    }

    /// Reads external RAM at 0xA000-0xBFFF.
    pub fn read_ram(&self, addr: u16) -> u8 {
        if let Some(v) = self.mbc.io_read(addr) {
            return v;
        }
        if let Some(v) = self.mbc.read_rtc() {
            return v;
        }
        let Some(offset) = self.mbc.ram_offset(addr) else {
            return 0xFF;
        };
        let Some(len) = self.ram_len_nonzero() else {
            return 0xFF;
        };
        let byte = self.ram.get(offset % len).copied().unwrap_or(0xFF);
        if matches!(self.mbc, Mbc::Mbc2(_)) {
            0xF0 | (byte & 0x0F)
        } else {
            byte
        }
    }

    /// Writes external RAM at 0xA000-0xBFFF (ignored when disabled).
    pub fn write_ram(&mut self, addr: u16, value: u8) {
        if self.mbc.io_write(addr, value) || self.mbc.write_rtc(value) {
            return;
        }
        let Some(offset) = self.mbc.ram_offset(addr) else {
            return;
        };
        let Some(len) = self.ram_len_nonzero() else {
            return;
        };
        let value = if matches!(self.mbc, Mbc::Mbc2(_)) {
            value & 0x0F
        } else {
            value
        };
        if let Some(slot) = self.ram.get_mut(offset % len) {
            *slot = value;
            self.ram_dirty = true;
        }
    }

    fn ram_len_nonzero(&self) -> Option<usize> {
        (!self.ram.is_empty()).then_some(self.ram.len())
    }

    /// The parsed header.
    pub fn header(&self) -> &CartridgeHeader {
        &self.header
    }

    /// Whether the cartridge has battery-backed RAM.
    pub fn has_battery(&self) -> bool {
        self.battery
    }

    /// RAM contents to persist; `Some` only with battery and non-empty RAM.
    pub fn battery_ram(&self) -> Option<&[u8]> {
        if let Mbc::Mbc7(m) = &self.mbc {
            return self.battery.then(|| m.eeprom_bytes());
        }
        (self.battery && !self.ram.is_empty()).then_some(self.ram.as_slice())
    }

    /// Loads a save file into RAM; the length must match exactly.
    pub fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        if let Mbc::Mbc7(m) = &mut self.mbc {
            return m.load_eeprom(data);
        }
        if data.len() != self.ram.len() {
            return Err(CoreError::StateMismatch(
                "The save file does not match this cartridge.".to_string(),
            ));
        }
        self.ram.copy_from_slice(data);
        Ok(())
    }

    /// Feeds the per-frame tilt input (X up, Y down, L left, R right of player 1).
    /// A no-op for cartridges without an accelerometer.
    pub fn set_tilt(&mut self, input: &InputState) {
        self.mbc.set_tilt(input);
    }

    /// Advances the cartridge clock (MBC3 RTC) by one normal-speed M-cycle
    /// (1/1 048 576 s of emulated time); the bus calls it at real-time rate.
    /// A no-op for cartridges without a clock.
    #[inline]
    pub fn tick_rtc(&mut self) {
        self.mbc.tick_rtc();
    }

    /// Returns and clears the "RAM written since last check" flag.
    pub fn take_ram_dirty(&mut self) -> bool {
        let eeprom = match &mut self.mbc {
            Mbc::Mbc7(m) => m.take_dirty(),
            _ => false,
        };
        std::mem::take(&mut self.ram_dirty) | eeprom
    }

    /// Serialises bank registers and RAM.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.mbc.save_state(w);
        w.write_blob(&self.ram);
    }

    /// Restores bank registers and RAM.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.mbc.load_state(r)?;
        let blob = r.read_blob()?;
        if blob.len() != self.ram.len() {
            return Err(CoreError::StateCorrupted(
                "Cartridge RAM size does not match the save state.".to_string(),
            ));
        }
        self.ram.copy_from_slice(blob);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_huc1;
#[cfg(test)]
mod tests_mbc;
#[cfg(test)]
mod tests_mbc7;
