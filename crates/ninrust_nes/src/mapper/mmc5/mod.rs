//! Mapper 5 (MMC5 / ExROM).
//!
//! Implemented: PRG modes 0-3 with RAM/ROM windows and write protect, CHR
//! modes 0-3 with set A/B selection and upper bits, nametable mapping
//! (CIRAM, ExRAM, fill mode), ExRAM CPU access, extended attributes,
//! vertical split screen, scanline IRQ and the 8x8 multiplier.
//!
//! Unsupported: the expansion audio ($5000-$5015, pulse channels and PCM).
//! Writes there are accepted and ignored; $5010 and $5015 read as 0.

mod chr;
mod nametable;
mod prg;
mod registers;
mod scanline;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_chr;
#[cfg(test)]
mod tests_ppu;

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use crate::mapper::board::{Board, MapperConfig};
use crate::mapper::memory::CartMemory;
use crate::mapper::mirroring::Mirroring;
use crate::ppu::bus::FetchKind;

/// Mapper 5 (MMC5 / ExROM).
#[derive(Debug, Clone)]
pub struct Mmc5 {
    header_mirroring: Mirroring,
    prg_mode: u8,
    chr_mode: u8,
    ram_protect_a: u8,
    ram_protect_b: u8,
    exram_mode: u8,
    nt_map: u8,
    fill_tile: u8,
    fill_attr: u8,
    /// $5113-$5117.
    prg_regs: [u8; 5],
    /// $5120-$5127, upper bits already merged.
    chr_a: [u16; 8],
    /// $5128-$512B, upper bits already merged.
    chr_b: [u16; 4],
    chr_upper: u8,
    last_set_b: bool,
    sprites_16: bool,
    split_ctrl: u8,
    split_scroll: u8,
    split_bank: u8,
    irq_compare: u8,
    irq_enabled: bool,
    irq_pending: bool,
    in_frame: bool,
    scanline: u8,
    last_nt_addr: u16,
    nt_match: u8,
    idle_cycles: u8,
    /// Background nametable fetches since the last scanline start.
    tile_counter: u8,
    ext_active: bool,
    ext_byte: u8,
    split_active: bool,
    split_row: u8,
    split_col: u8,
    split_fine_y: u8,
    mult_a: u8,
    mult_b: u8,
    exram: [u8; 0x400],
}

impl Mmc5 {
    /// Builds the board from the header configuration.
    pub fn new(config: &MapperConfig) -> Self {
        Self {
            header_mirroring: config.mirroring,
            prg_mode: 3,
            chr_mode: 0,
            ram_protect_a: 0,
            ram_protect_b: 0,
            exram_mode: 0,
            nt_map: 0,
            fill_tile: 0,
            fill_attr: 0,
            prg_regs: [0, 0xFF, 0xFF, 0xFF, 0xFF],
            chr_a: [0; 8],
            chr_b: [0; 4],
            chr_upper: 0,
            last_set_b: false,
            sprites_16: false,
            split_ctrl: 0,
            split_scroll: 0,
            split_bank: 0,
            irq_compare: 0,
            irq_enabled: false,
            irq_pending: false,
            in_frame: false,
            scanline: 0,
            last_nt_addr: 0xFFFF,
            nt_match: 0,
            idle_cycles: 0,
            tile_counter: 0,
            ext_active: false,
            ext_byte: 0,
            split_active: false,
            split_row: 0,
            split_col: 0,
            split_fine_y: 0,
            mult_a: 0xFF,
            mult_b: 0xFF,
            exram: [0; 0x400],
        }
    }
}

impl Board for Mmc5 {
    fn cpu_read(&mut self, mem: &mut CartMemory, addr: u16) -> Option<u8> {
        self.read_cpu(mem, addr)
    }

    fn cpu_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        self.write_cpu(mem, addr, value);
    }

    fn chr_read(&mut self, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
        self.read_pattern(mem, addr, kind)
    }

    fn chr_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        self.write_pattern(mem, addr, value);
    }

    fn mirroring(&self) -> Mirroring {
        self.best_effort_mirroring()
    }

    fn nametable_read(&mut self, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
        self.read_nametable(mem, addr, kind)
    }

    fn nametable_write(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        self.write_nametable(mem, addr, value);
    }

    fn notify_address(&mut self, addr: u16) {
        self.watch_address(addr);
    }

    fn snoop_ppu_register(&mut self, reg: u16, value: u8) {
        self.snoop_register(reg, value);
    }

    fn cpu_cycle(&mut self) {
        self.tick_cpu_cycle();
    }

    fn irq_pending(&self) -> bool {
        self.irq_pending && self.irq_enabled
    }

    fn save_state(&self, w: &mut StateWriter) {
        self.write_state(w);
    }

    fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.read_state(r)
    }
}
