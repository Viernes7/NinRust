//! The `Snes` system that ties every component together (F9.12).
//!
//! [`Snes`] owns the 65C816 and the [`Bus`] (which owns every other device)
//! and implements `ninrust_core::System`. The scheduler in `sched.rs` runs the
//! console one scanline at a time.

mod region;
mod sched;
mod system;
#[cfg(test)]
mod tests_snes;
#[cfg(test)]
mod tests_support;

pub use region::SnesRegion;

use ninrust_core::{CoreError, CoreResult, RomImage, SystemKind};

use crate::bus::Bus;
use crate::cart::Cartridge;
use crate::cpu::Cpu;

/// Output audio sample rate in Hz.
pub const SAMPLE_RATE: u32 = 48_000;
/// Save-state payload version.
pub const STATE_VERSION: u16 = 1;

/// A complete Super Nintendo / Super Famicom.
pub struct Snes {
    pub(crate) cpu: Cpu,
    pub(crate) bus: Bus,
    pub(crate) region: SnesRegion,
    rom: Box<[u8]>,
    rom_crc32: u32,
}

impl Snes {
    /// Builds a console for `rom`, detecting the region from the header.
    pub fn new(rom: &RomImage) -> CoreResult<Self> {
        Self::build(rom, None)
    }

    /// Builds a console forcing the region.
    pub fn with_region(rom: &RomImage, region: SnesRegion) -> CoreResult<Self> {
        Self::build(rom, Some(region))
    }

    /// Convenience constructor for tests and examples.
    pub fn from_bytes(bytes: &[u8]) -> CoreResult<Self> {
        let image = RomImage::new("rom.smc", SystemKind::Snes, bytes.to_vec())?;
        Self::new(&image)
    }

    fn build(rom: &RomImage, forced: Option<SnesRegion>) -> CoreResult<Self> {
        if rom.kind() != SystemKind::Snes {
            return Err(CoreError::UnsupportedCartridge(format!(
                "{} cartridges cannot run on a SNES.",
                rom.kind().display_name()
            )));
        }
        let cart = Cartridge::new(rom.data())?;
        let region = forced.unwrap_or_else(|| SnesRegion::from_pal(cart.header().pal));
        let mut bus = Bus::new(cart, region.is_pal());
        let mut cpu = Cpu::new();
        cpu.reset(&mut bus);
        Ok(Self {
            cpu,
            bus,
            region,
            rom: rom.data().into(),
            rom_crc32: rom.crc32(),
        })
    }

    /// Region this console runs as.
    pub fn region(&self) -> SnesRegion {
        self.region
    }

    /// The 65C816, for inspection.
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

    /// Builds a power-on bus around the stored ROM (keeps nothing).
    pub(crate) fn fresh_bus(&self) -> CoreResult<Bus> {
        Ok(Bus::new(Cartridge::new(&self.rom)?, self.region.is_pal()))
    }

    pub(crate) fn rom_crc32(&self) -> u32 {
        self.rom_crc32
    }
}
