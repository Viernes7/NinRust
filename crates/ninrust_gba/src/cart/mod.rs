//! Game Boy Advance cartridge: ROM plus SRAM / Flash / EEPROM save memory.

mod detect;
mod eeprom;
mod flash;
mod rom;
mod state;

#[cfg(test)]
mod tests_eeprom;
#[cfg(test)]
mod tests_rom_save;

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

pub use detect::SaveKind;
use eeprom::Eeprom;
use flash::Flash;
use rom::Rom;

/// SRAM size in bytes.
pub const SRAM_SIZE: usize = 32 * 1024;
const EEPROM_SMALL_ROM_LIMIT: usize = 16 * 1024 * 1024;

/// Save memory backend.
#[derive(Clone)]
enum Backup {
    None,
    Sram(Vec<u8>),
    Flash(Flash),
    Eeprom(Eeprom),
}

/// A GBA cartridge.
#[derive(Clone)]
pub struct Cartridge {
    rom: Rom,
    kind: SaveKind,
    backup: Backup,
    dirty: bool,
}

impl Cartridge {
    /// Builds a cartridge, detecting the save type from the ROM contents.
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        let kind = detect::detect_save_kind(rom);
        Self::with_save_kind(rom, kind)
    }

    /// Builds a cartridge with an explicit save type.
    pub fn with_save_kind(rom: &[u8], kind: SaveKind) -> CoreResult<Self> {
        let backup = match kind {
            SaveKind::None => Backup::None,
            SaveKind::Sram => Backup::Sram(vec![0xFF; SRAM_SIZE]),
            SaveKind::Flash64 => Backup::Flash(Flash::new(false)),
            SaveKind::Flash128 => Backup::Flash(Flash::new(true)),
            SaveKind::Eeprom => Backup::Eeprom(Eeprom::new()),
        };
        Ok(Self {
            rom: Rom::new(rom)?,
            kind,
            backup,
            dirty: false,
        })
    }

    /// ROM byte read (all ROM regions mirror; open bus past the end).
    pub fn read_rom8(&self, addr: u32) -> u8 {
        self.rom.read8(addr)
    }

    /// ROM halfword read.
    pub fn read_rom16(&self, addr: u32) -> u16 {
        self.rom.read16(addr)
    }

    /// ROM word read.
    pub fn read_rom32(&self, addr: u32) -> u32 {
        self.rom.read32(addr)
    }

    /// ROM size in bytes (padded to even).
    pub fn rom_size(&self) -> usize {
        self.rom.bytes().len()
    }

    /// The ROM image.
    pub fn rom(&self) -> &[u8] {
        self.rom.bytes()
    }

    /// Game title (header 0xA0, 12 bytes, trailing NULs trimmed).
    pub fn title(&self) -> String {
        let raw = &self.rom.bytes()[0xA0..0xAC];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..end]).into_owned()
    }

    /// Game code (header 0xAC, 4 bytes).
    pub fn game_code(&self) -> String {
        String::from_utf8_lossy(&self.rom.bytes()[0xAC..0xB0]).into_owned()
    }

    /// Type of save memory.
    pub fn save_kind(&self) -> SaveKind {
        self.kind
    }

    /// 8-bit read from the 0x0E region (SRAM / Flash); 0xFF otherwise.
    pub fn save_read8(&self, addr: u32) -> u8 {
        match &self.backup {
            Backup::Sram(ram) => ram[(addr & 0x7FFF) as usize],
            Backup::Flash(f) => f.read(addr),
            _ => 0xFF,
        }
    }

    /// 8-bit write to the 0x0E region (SRAM / Flash).
    pub fn save_write8(&mut self, addr: u32, value: u8) {
        let changed = match &mut self.backup {
            Backup::Sram(ram) => {
                let slot = &mut ram[(addr & 0x7FFF) as usize];
                let changed = *slot != value;
                *slot = value;
                changed
            }
            Backup::Flash(f) => f.write(addr, value),
            _ => false,
        };
        self.dirty |= changed;
    }

    /// True when `addr` is routed to the EEPROM instead of the ROM.
    pub fn is_eeprom_addr(&self, addr: u32) -> bool {
        if self.kind != SaveKind::Eeprom {
            return false;
        }
        if self.rom_size() <= EEPROM_SMALL_ROM_LIMIT {
            (0x0D00_0000..=0x0DFF_FFFF).contains(&addr)
        } else {
            (0x0DFF_FF00..=0x0DFF_FFFF).contains(&addr)
        }
    }

    /// DMA3 burst length hint used to detect the EEPROM size.
    pub fn eeprom_transfer_len(&mut self, len: u32) {
        if let Backup::Eeprom(e) = &mut self.backup {
            e.transfer_len(len);
        }
    }

    /// EEPROM halfword read (only bit 0 carries data).
    pub fn eeprom_read16(&mut self, _addr: u32) -> u16 {
        match &mut self.backup {
            Backup::Eeprom(e) => e.read(),
            _ => 1,
        }
    }

    /// EEPROM halfword write (only bit 0 matters).
    pub fn eeprom_write16(&mut self, _addr: u32, value: u16) {
        if let Backup::Eeprom(e) = &mut self.backup {
            self.dirty |= e.write(value);
        }
    }

    /// The whole save memory (EEPROM: current size, 8 KiB while unknown).
    pub fn battery_ram(&self) -> Option<&[u8]> {
        match &self.backup {
            Backup::None => None,
            Backup::Sram(ram) => Some(ram),
            Backup::Flash(f) => Some(f.data()),
            Backup::Eeprom(e) => Some(e.data()),
        }
    }

    /// Loads a save file; the size must fit the save type.
    pub fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        match &mut self.backup {
            Backup::None => Ok(()),
            Backup::Sram(ram) => {
                if data.len() != SRAM_SIZE {
                    return Err(CoreError::StateMismatch(format!(
                        "SRAM save must be {SRAM_SIZE} bytes, got {}",
                        data.len()
                    )));
                }
                ram.copy_from_slice(data);
                Ok(())
            }
            Backup::Flash(f) => f.load(data),
            Backup::Eeprom(e) => e.load(data),
        }
    }

    /// True once if save memory changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Serializes save memory and backend state (the ROM is not saved).
    pub fn save_state(&self, w: &mut StateWriter) {
        state::save(self, w);
    }

    /// Restores a state made with the same save type.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        state::load(self, r)
    }
}
