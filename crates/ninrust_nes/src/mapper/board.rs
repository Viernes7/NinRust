//! The contract every mapper (cartridge board) implements.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::memory::CartMemory;
use super::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Construction parameters taken from the cartridge header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapperConfig {
    /// iNES / NES 2.0 mapper number.
    pub number: u16,
    /// NES 2.0 submapper (0 for iNES 1.0).
    pub submapper: u8,
    /// Mirroring wired by the header (used by boards without mirroring control).
    pub mirroring: Mirroring,
    /// PRG ROM size in bytes.
    pub prg_rom_len: usize,
    /// CHR ROM or CHR RAM size in bytes.
    pub chr_len: usize,
    /// Whether CHR is RAM.
    pub chr_is_ram: bool,
    /// PRG RAM size in bytes (0 = none).
    pub prg_ram_len: usize,
    /// Whether PRG RAM is battery-backed.
    pub battery: bool,
}

/// A cartridge board. The cartridge owns the [`CartMemory`] and passes it in
/// on every call, so boards hold only their registers.
///
/// Call order guaranteed by the cartridge: every PPU access first calls
/// [`Board::notify_address`] with the address, then `chr_*` (0x0000-0x1FFF)
/// or `nametable_*` (0x2000-0x3EFF). [`Board::cpu_cycle`] runs once per CPU
/// cycle (the M2 clock), after that cycle's PPU dots.
pub trait Board {
    /// CPU read in 0x4020-0xFFFF (expansion area, PRG RAM, PRG ROM).
    /// `None` means nothing drives the bus (open bus).
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8>;

    /// CPU write in 0x4020-0xFFFF (registers, PRG RAM).
    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8);

    /// Pattern-table read, `addr` in 0x0000-0x1FFF.
    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8;

    /// Pattern-table write, `addr` in 0x0000-0x1FFF (CHR RAM only).
    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8);

    /// Current nametable mirroring.
    fn mirroring(&self) -> Mirroring;

    /// Nametable read, `addr` in 0x2000-0x3EFF. Default: CIRAM via
    /// [`Board::mirroring`].
    fn nametable_read(&mut self, mem: &mut CartMemory, addr: u16, _kind: FetchKind) -> u8 {
        let i = self.mirroring().vram_index(addr);
        mem.ciram.get(i).copied().unwrap_or(0)
    }

    /// Nametable write, `addr` in 0x2000-0x3EFF. Default: CIRAM via
    /// [`Board::mirroring`].
    fn nametable_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        let i = self.mirroring().vram_index(addr);
        if let Some(slot) = mem.ciram.get_mut(i) {
            *slot = value;
        }
    }

    /// The PPU put `addr` on its address bus (every fetch, plus PPUADDR
    /// updates). Used to watch A12 (MMC3) or fetch patterns (MMC5).
    fn notify_address(&mut self, _addr: u16) {}

    /// Same as [`Board::notify_address`] for a PPU read, which also tells the
    /// board why the PPU is fetching. Default: forwards to
    /// [`Board::notify_address`], ignoring the kind.
    fn notify_fetch(&mut self, addr: u16, _kind: FetchKind) {
        self.notify_address(addr);
    }

    /// The CPU wrote PPU register `reg` (0x2000-0x2007, already mirrored
    /// down). MMC5 snoops PPUCTRL/PPUMASK this way.
    fn snoop_ppu_register(&mut self, _reg: u16, _value: u8) {}

    /// One CPU (M2) cycle elapsed. Cycle-based IRQ counters tick here.
    fn cpu_cycle(&mut self) {}

    /// Whether the board asserts the CPU IRQ line.
    fn irq_pending(&self) -> bool {
        false
    }

    /// Serialises the board registers (not the memory).
    fn save_state(&self, w: &mut StateWriter);

    /// Restores the board registers.
    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()>;
}
