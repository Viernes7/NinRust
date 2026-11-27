//! Mappers (cartridge boards): the [`Board`] contract, shared memory and the
//! [`Mapper`] enum, which dispatches by `match` (no dynamic dispatch on the
//! hot path).

pub mod board;
pub mod memory;
pub mod mirroring;

pub mod axrom;
pub mod camerica;
pub mod cnrom;
pub mod fme7;
pub mod gxrom;
pub mod mapper50;
pub mod mmc1;
pub mod mmc3;
pub mod mmc5;
pub mod nrom;
pub mod uxrom;

pub use board::{Board, MapperConfig};
pub use memory::CartMemory;
pub use mirroring::Mirroring;

use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use crate::ppu::bus::FetchKind;

/// Mapper numbers this core supports.
pub const SUPPORTED: [u16; 11] = [0, 1, 2, 3, 4, 5, 7, 50, 66, 69, 71];

/// PRG RAM size used when the header does not state one (iNES 1.0).
pub fn default_prg_ram_len(number: u16) -> usize {
    match number {
        5 => 0x1_0000,
        _ => 0x2000,
    }
}

/// Any supported board.
#[derive(Debug, Clone)]
pub enum Mapper {
    /// Mapper 0.
    Nrom(nrom::Nrom),
    /// Mapper 1.
    Mmc1(mmc1::Mmc1),
    /// Mapper 2.
    Uxrom(uxrom::Uxrom),
    /// Mapper 3.
    Cnrom(cnrom::Cnrom),
    /// Mapper 4.
    Mmc3(mmc3::Mmc3),
    /// Mapper 5.
    Mmc5(Box<mmc5::Mmc5>),
    /// Mapper 7.
    Axrom(axrom::Axrom),
    /// Mapper 50.
    Mapper50(mapper50::Mapper50),
    /// Mapper 66.
    Gxrom(gxrom::Gxrom),
    /// Mapper 69.
    Fme7(fme7::Fme7),
    /// Mapper 71.
    Camerica(camerica::Camerica),
}

macro_rules! dispatch {
    ($self:expr, $b:ident => $e:expr) => {
        match $self {
            Mapper::Nrom($b) => $e,
            Mapper::Mmc1($b) => $e,
            Mapper::Uxrom($b) => $e,
            Mapper::Cnrom($b) => $e,
            Mapper::Mmc3($b) => $e,
            Mapper::Mmc5($b) => $e,
            Mapper::Axrom($b) => $e,
            Mapper::Mapper50($b) => $e,
            Mapper::Gxrom($b) => $e,
            Mapper::Fme7($b) => $e,
            Mapper::Camerica($b) => $e,
        }
    };
}

impl Mapper {
    /// Builds the board for `config.number`; unknown numbers fail with
    /// "Unsupported mapper N.".
    pub fn new(config: &MapperConfig) -> CoreResult<Self> {
        Ok(match config.number {
            0 => Mapper::Nrom(nrom::Nrom::new(config)),
            1 => Mapper::Mmc1(mmc1::Mmc1::new(config)),
            2 => Mapper::Uxrom(uxrom::Uxrom::new(config)),
            3 => Mapper::Cnrom(cnrom::Cnrom::new(config)),
            4 => Mapper::Mmc3(mmc3::Mmc3::new(config)),
            5 => Mapper::Mmc5(Box::new(mmc5::Mmc5::new(config))),
            7 => Mapper::Axrom(axrom::Axrom::new(config)),
            50 => Mapper::Mapper50(mapper50::Mapper50::new(config)),
            66 => Mapper::Gxrom(gxrom::Gxrom::new(config)),
            69 => Mapper::Fme7(fme7::Fme7::new(config)),
            71 => Mapper::Camerica(camerica::Camerica::new(config)),
            n => {
                return Err(CoreError::UnsupportedCartridge(format!(
                    "Unsupported mapper {n}."
                )));
            }
        })
    }

    /// See [`Board::cpu_read`].
    pub fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        dispatch!(self, b => b.cpu_read(mem, addr))
    }

    /// See [`Board::cpu_write`].
    pub fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        dispatch!(self, b => b.cpu_write(mem, addr, value))
    }

    /// See [`Board::chr_read`].
    pub fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
        dispatch!(self, b => b.chr_read(mem, addr, kind))
    }

    /// See [`Board::chr_write`].
    pub fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        dispatch!(self, b => b.chr_write(mem, addr, value))
    }

    /// See [`Board::mirroring`].
    pub fn mirroring(&self) -> Mirroring {
        dispatch!(self, b => b.mirroring())
    }

    /// See [`Board::nametable_read`].
    pub fn nametable_read(&mut self, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
        dispatch!(self, b => b.nametable_read(mem, addr, kind))
    }

    /// See [`Board::nametable_write`].
    pub fn nametable_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        dispatch!(self, b => b.nametable_write(mem, addr, value))
    }

    /// See [`Board::notify_address`].
    pub fn notify_address(&mut self, addr: u16) {
        dispatch!(self, b => b.notify_address(addr))
    }

    /// See [`Board::notify_fetch`].
    pub fn notify_fetch(&mut self, addr: u16, kind: FetchKind) {
        dispatch!(self, b => b.notify_fetch(addr, kind))
    }

    /// See [`Board::snoop_ppu_register`].
    pub fn snoop_ppu_register(&mut self, reg: u16, value: u8) {
        dispatch!(self, b => b.snoop_ppu_register(reg, value))
    }

    /// See [`Board::cpu_cycle`].
    pub fn cpu_cycle(&mut self) {
        dispatch!(self, b => b.cpu_cycle())
    }

    /// See [`Board::irq_pending`].
    pub fn irq_pending(&self) -> bool {
        dispatch!(self, b => b.irq_pending())
    }

    /// See [`Board::save_state`].
    pub fn save_state(&self, w: &mut StateWriter) {
        dispatch!(self, b => b.save_state(w))
    }

    /// See [`Board::load_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        dispatch!(self, b => b.load_state(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(number: u16) -> MapperConfig {
        MapperConfig {
            number,
            submapper: 0,
            mirroring: Mirroring::Vertical,
            prg_rom_len: 0x8000,
            chr_len: 0x2000,
            chr_is_ram: false,
            prg_ram_len: 0x2000,
            battery: false,
        }
    }

    #[test]
    fn every_supported_number_builds() {
        for n in SUPPORTED {
            assert!(Mapper::new(&config(n)).is_ok(), "mapper {n}");
        }
    }

    #[test]
    fn unknown_mapper_is_rejected_with_its_number() {
        match Mapper::new(&config(255)) {
            Err(e) => assert!(e.to_string().contains("Unsupported mapper 255.")),
            Ok(_) => panic!("mapper 255 must be rejected"),
        }
    }

    #[test]
    fn mmc5_gets_64_kib_of_prg_ram_by_default() {
        assert_eq!(default_prg_ram_len(5), 0x1_0000);
        assert_eq!(default_prg_ram_len(0), 0x2000);
    }
}
