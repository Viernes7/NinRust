//! Game Boy (DMG) and Game Boy Color (CGB) emulation core for NinRust.
//!
//! Timing model: the SM83 CPU drives the machine one M-cycle (4 T-cycles) at a
//! time through [`cpu::CpuBus`]; every bus access advances timer, PPU, APU and DMA.
//! In CGB double speed the CPU, timer, serial port and OAM DMA run twice as
//! fast, while PPU, APU, HDMA and the cartridge clock keep real time.

pub mod apu;
pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod dma;
pub mod hdma;
pub mod interrupts;
pub mod joypad;
pub mod mbc;
pub mod model;
pub mod ppu;
pub mod serial;
mod state;
pub mod timer;
pub mod wram;

pub mod gameboy;
pub use gameboy::GameBoy;
pub use model::Model;
