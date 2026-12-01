//! NES (Famicom) emulation core for NinRust.
//!
//! Timing model: the 2A03 CPU drives the machine. Every CPU bus access
//! (`cpu::bus::CpuBus::read` / `write`) is exactly one CPU cycle, during which
//! the bus advances the PPU by three dots (NTSC; PAL: 3.2 on average, in a
//! 3,3,3,3,4 pattern), the APU by one cycle and the cartridge mapper by one M2
//! cycle. The region ([`Region`]) selects the PPU frame length, the APU tables
//! and the CPU clock. Interrupt lines are sampled as they were
//! before the most recent cycle, which reproduces the 6502's polling on the
//! second-to-last cycle of each instruction.
//!
//! Ownership: the bus owns RAM, PPU, APU, cartridge and controllers; the CPU
//! is separate and receives `&mut` bus on every step. The PPU reaches pattern
//! tables and nametables through `ppu::bus::PpuBus`, implemented by the
//! cartridge (which also owns the console's nametable VRAM, because the
//! mapper controls its mirroring).

pub mod apu;
pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod joypad;
pub mod joypad_fourscore;
pub mod mapper;
pub mod nes;
pub mod ppu;
pub mod region;
#[cfg(test)]
mod tests_fourscore;
pub use nes::Nes;
pub use region::Region;
