//! Game Boy (DMG) emulation core for NinRust; Game Boy Color support arrives in F5.
//!
//! Timing model: the SM83 CPU drives the machine one M-cycle (4 T-cycles) at a
//! time through [`cpu::CpuBus`]; every bus access advances timer, PPU, APU and DMA.

pub mod apu;
pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod dma;
pub mod interrupts;
pub mod joypad;
pub mod mbc;
pub mod ppu;
pub mod serial;
mod state;
pub mod timer;

pub mod gameboy;
pub use gameboy::GameBoy;
