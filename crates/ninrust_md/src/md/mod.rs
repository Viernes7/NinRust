//! The Mega Drive `System`: 68000, Z80 and bus glued to the frontend contract.

mod compat;
mod region;
mod sched;
mod system;
#[cfg(test)]
mod tests_audio_state;
#[cfg(test)]
mod tests_compat;
#[cfg(test)]
mod tests_eeprom;
#[cfg(test)]
mod tests_gun;
#[cfg(test)]
mod tests_gun_hold;
#[cfg(test)]
mod tests_mapper;
#[cfg(test)]
mod tests_md;
#[cfg(test)]
mod tests_sched;

pub use region::MdRegion;

use ninrust_core::{CoreError, CoreResult, RomImage, SystemKind};

use crate::bus::Bus;
use crate::cart::Cartridge;
use crate::io::{Io, is_justifier_game};
use crate::m68k::M68k;
use crate::z80::Z80;

/// Output audio sample rate in Hz.
pub const SAMPLE_RATE: u32 = 48_000;
/// Save-state payload version.
pub const STATE_VERSION: u16 = 4;
/// MCLK cycles in one scanline.
pub const LINE_MCLK: u32 = 3420;

/// A complete Mega Drive: 68000, Z80 and the bus that owns every device.
pub struct MegaDrive {
    pub(crate) m68k: M68k,
    pub(crate) z80: Z80,
    pub(crate) bus: Bus,
    pub(crate) region: MdRegion,
    rom: Box<[u8]>,
    rom_crc32: u32,
    /// 68000 time credit in MCLK (negative = the CPU is ahead of the line).
    pub(crate) m68k_credit: i32,
    /// Z80 time credit in MCLK.
    pub(crate) z80_credit: i32,
    /// PSG time credit in MCLK.
    pub(crate) psg_credit: u32,
    /// Line position (MCLK) up to which Z80/PSG have been caught up.
    pub(crate) synced: u32,
    pub(crate) scratch: Vec<i32>,
}

impl MegaDrive {
    /// Builds a console for `rom`, detecting the region from the header.
    pub fn new(rom: &RomImage) -> CoreResult<Self> {
        Self::build(rom, None)
    }

    /// Builds a console forcing the region.
    pub fn with_region(rom: &RomImage, region: MdRegion) -> CoreResult<Self> {
        Self::build(rom, Some(region))
    }

    /// Convenience constructor for tests and examples.
    pub fn from_bytes(bytes: &[u8]) -> CoreResult<Self> {
        let image = RomImage::new("rom.gen", SystemKind::MegaDrive, bytes.to_vec())?;
        Self::new(&image)
    }

    fn build(rom: &RomImage, forced: Option<MdRegion>) -> CoreResult<Self> {
        if rom.kind() != SystemKind::MegaDrive {
            return Err(CoreError::UnsupportedCartridge(format!(
                "{} cartridges cannot run on a Mega Drive.",
                rom.kind().display_name()
            )));
        }
        let cart = Cartridge::new(rom.data())?;
        let region = forced.unwrap_or_else(|| MdRegion::detect(&cart.region_codes()));
        let mut bus = Self::make_bus(cart, region);
        let mut m68k = M68k::new();
        m68k.set_line_ops_as_branch(compat::needs_line_branch(rom.data()));
        m68k.reset(&mut bus);
        Ok(Self {
            m68k,
            z80: Z80::new(),
            bus,
            region,
            rom: rom.data().into(),
            rom_crc32: rom.crc32(),
            m68k_credit: 0,
            z80_credit: 0,
            psg_credit: 0,
            synced: 0,
            scratch: Vec::new(),
        })
    }

    fn make_bus(cart: Cartridge, region: MdRegion) -> Bus {
        let six = cart.header().supports_six_button();
        let mut bus = Bus::new(cart, region.is_pal());
        bus.io = Io::new(region.is_pal(), region.is_overseas(), six);
        let h = bus.cart.header();
        if is_justifier_game(&h.product_code, &h.overseas_title) {
            bus.io.attach_justifier();
            bus.gun_h32_x_offset =
                crate::bus::gun_h32_x_offset_mclk(&h.product_code, &h.overseas_title);
        }
        bus
    }

    /// Region this console runs as.
    pub fn region(&self) -> MdRegion {
        self.region
    }

    /// The 68000, for inspection.
    pub fn m68k(&self) -> &M68k {
        &self.m68k
    }

    /// The Z80, for inspection.
    pub fn z80(&self) -> &Z80 {
        &self.z80
    }

    /// The bus, for inspection.
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    /// Mutable bus (tests and debugging tools).
    pub fn bus_mut(&mut self) -> &mut Bus {
        &mut self.bus
    }

    /// Builds a fresh power-on machine around the stored ROM (keeps nothing).
    pub(crate) fn fresh_bus(&self) -> CoreResult<Bus> {
        Ok(Self::make_bus(Cartridge::new(&self.rom)?, self.region))
    }

    pub(crate) fn rom_crc32(&self) -> u32 {
        self.rom_crc32
    }
}
