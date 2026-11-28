//! The Game Boy Advance `System`: CPU + bus glued to the frontend contract.

mod run;
mod swi;
mod system;

#[cfg(test)]
mod tests_gba;
#[cfg(test)]
mod tests_rom;

use ninrust_core::{CoreError, CoreResult, RomImage, SystemKind};

use crate::bus::Bus;
use crate::cart::Cartridge;
use crate::cpu::Cpu;

/// Output audio sample rate in Hz.
pub const SAMPLE_RATE: u32 = 48_000;
/// Save-state payload version.
pub const STATE_VERSION: u16 = 1;
/// Cycles in one frame.
pub const FRAME_CYCLES: u64 = 280_896;
/// Cartridge entry point.
const ROM_ENTRY: u32 = 0x0800_0000;

/// A complete GBA: ARM7TDMI, bus (PPU, APU, DMA, timers, cartridge) and the ROM copy used by reset.
pub struct Gba {
    cpu: Cpu,
    bus: Bus,
    rom: Box<[u8]>,
    rom_crc32: u32,
}

impl Gba {
    /// Builds a GBA for `rom` and boots straight into the cartridge (HLE BIOS).
    pub fn new(rom: &RomImage) -> CoreResult<Self> {
        if rom.kind() != SystemKind::GameBoyAdvance {
            return Err(CoreError::UnsupportedCartridge(format!(
                "{} cartridges cannot run on a Game Boy Advance.",
                rom.kind().display_name()
            )));
        }
        let (cpu, bus) = Self::build(rom.data())?;
        Ok(Self {
            cpu,
            bus,
            rom: rom.data().into(),
            rom_crc32: rom.crc32(),
        })
    }

    /// Convenience constructor for tests and examples.
    pub fn from_bytes(bytes: &[u8]) -> CoreResult<Self> {
        let image = RomImage::new("rom.gba", SystemKind::GameBoyAdvance, bytes.to_vec())?;
        Self::new(&image)
    }

    /// The CPU, for inspection.
    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    /// The bus, for inspection.
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    /// Mutable bus (tests and debugging tools).
    pub fn bus_mut(&mut self) -> &mut Bus {
        &mut self.bus
    }

    fn build(rom: &[u8]) -> CoreResult<(Cpu, Bus)> {
        let bus = Self::blank_bus(rom)?;
        let mut cpu = Cpu::new();
        cpu.boot_to_rom(ROM_ENTRY);
        Ok((cpu, bus))
    }

    fn blank_bus(rom: &[u8]) -> CoreResult<Bus> {
        Ok(Bus::new(Cartridge::new(rom)?, SAMPLE_RATE))
    }
}
