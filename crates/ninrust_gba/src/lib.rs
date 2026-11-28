//! Game Boy Advance emulation core for NinRust.
//!
//! Timing model: instruction-level ARM7TDMI with per-access wait states,
//! synchronised with the PPU per scanline (1232 cycles per line, 228 lines,
//! 280 896 cycles per frame at 16.78 MHz). The BIOS is emulated (HLE).

pub mod apu;
pub mod bus;
pub mod cart;
pub mod cpu;
pub mod dma;
pub mod gba;
pub mod hle_bios;
pub mod irq;
pub mod keypad;
pub mod ppu;
pub mod timers;

pub use gba::{Gba, SAMPLE_RATE};
