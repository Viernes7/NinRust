//! System bus: memory map, access timing and B-bus routing (F9.11).
//!
//! The bus owns every device the 65C816 can reach and the master clock. Each
//! CPU access adds its cost (6, 8 or 12 MCLK) to the clock; the scheduler of
//! the `Snes` system drives the per-line calls ([`Bus::begin_line`],
//! [`Bus::run_hdma_init`], [`Bus::run_hdma_line`], [`Bus::catch_up_apu`]).

mod cpubus;
mod state;
#[cfg(test)]
mod tests_bus;
mod view;

use crate::apu::Apu;
use crate::cart::Cartridge;
use crate::dma::Dma;
use crate::io::CpuIo;
use crate::ppu::Ppu;
use view::{View, WRAM_SIZE};

/// MCLK in one scanline.
pub const LINE_MCLK: u32 = 1364;
/// MCLK of DRAM refresh charged at the start of every line.
pub const REFRESH_MCLK: u32 = 40;
/// SPC700 clock in Hz.
const SPC_HZ: u64 = 1_024_000;
/// Master clock in Hz (NTSC).
const MCLK_NTSC: u64 = 21_477_272;
/// Master clock in Hz (PAL).
const MCLK_PAL: u64 = 21_281_370;

/// The SNES system bus.
pub struct Bus {
    /// Cartridge (ROM, SRAM, DSP-1).
    pub cart: Cartridge,
    /// 128 KiB of work RAM.
    pub wram: Vec<u8>,
    /// Picture processing unit.
    pub ppu: Ppu,
    /// Audio processing unit.
    pub apu: Apu,
    /// DMA controller.
    pub dma: Dma,
    /// CPU I/O registers.
    pub io: CpuIo,
    /// CPU open-bus value (last byte read or written).
    pub mdr: u8,
    /// MCLK elapsed in the current line (may exceed [`LINE_MCLK`]).
    pub mclk_in_line: u32,
    /// Current line.
    pub line: u16,
    /// Total MCLK since power-on.
    pub mclk_total: u64,
    pub(super) wram_addr: u32,
    pub(super) pal: bool,
    /// `mclk_total` value at the last APU catch-up.
    pub(super) apu_synced: u64,
    /// Fractional SPC cycles, scaled by the master clock rate.
    pub(super) apu_acc: u64,
}

impl Bus {
    /// Creates a bus around a cartridge.
    pub fn new(cart: Cartridge, pal: bool) -> Self {
        Self {
            cart,
            wram: vec![0; WRAM_SIZE],
            ppu: Ppu::new(pal),
            apu: Apu::new(),
            dma: Dma::new(),
            io: CpuIo::new(),
            mdr: 0,
            // The first `begin_line` must not add a partial line.
            mclk_in_line: LINE_MCLK,
            line: 0,
            mclk_total: 0,
            wram_addr: 0,
            pal,
            apu_synced: 0,
            apu_acc: 0,
        }
    }

    /// Master clock rate in Hz for the current region.
    fn mclk_hz(&self) -> u64 {
        if self.pal { MCLK_PAL } else { MCLK_NTSC }
    }

    /// Advances the clock by `mclk` master cycles.
    pub fn add_time(&mut self, mclk: u32) {
        self.mclk_in_line = self.mclk_in_line.saturating_add(mclk);
        self.mclk_total += u64::from(mclk);
        self.io.advance_auto_read(mclk);
    }

    /// Horizontal counter (0-340) derived from the position in the line.
    pub fn h_counter(&self) -> u16 {
        (self.mclk_in_line / 4).min(340) as u16
    }

    /// Starts line `line`: completes the previous line (carrying any
    /// overshoot), charges the DRAM refresh and lets `io` handle V-blank/NMI.
    pub fn begin_line(&mut self, line: u16) {
        let carry = self.mclk_in_line.saturating_sub(LINE_MCLK);
        let rest = LINE_MCLK.saturating_sub(self.mclk_in_line);
        self.mclk_total += u64::from(rest);
        self.mclk_in_line = carry;
        self.line = line;
        self.io.on_line(line, self.ppu.vblank_line());
        self.add_time(REFRESH_MCLK);
    }

    /// Runs HDMA initialization (line 0) and charges its time.
    pub fn run_hdma_init(&mut self) {
        let (mut view, dma) = self.split();
        let mclk = dma.hdma_init(&mut view);
        self.add_time(mclk);
    }

    /// Runs the HDMA transfers of the current line and charges their time.
    pub fn run_hdma_line(&mut self) {
        let (mut view, dma) = self.split();
        let mclk = dma.hdma_line(&mut view);
        self.add_time(mclk);
    }

    fn split(&mut self) -> (View<'_>, &mut Dma) {
        let h = self.h_counter();
        (
            View {
                cart: &mut self.cart,
                wram: &mut self.wram,
                ppu: &mut self.ppu,
                apu: &mut self.apu,
                io: &mut self.io,
                wram_addr: &mut self.wram_addr,
                mdr: self.mdr,
                h,
                v: self.line,
            },
            &mut self.dma,
        )
    }

    /// Runs the APU for the SPC cycles accumulated since the last call.
    pub fn catch_up_apu(&mut self) {
        let delta = self.mclk_total - self.apu_synced;
        self.apu_synced = self.mclk_total;
        let hz = self.mclk_hz();
        self.apu_acc += delta * SPC_HZ;
        let cycles = self.apu_acc / hz;
        self.apu_acc %= hz;
        if cycles > 0 {
            self.apu.run(cycles);
        }
    }
}
