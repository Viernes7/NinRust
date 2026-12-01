//! Super Nintendo / Super Famicom emulation core for NinRust.
//!
//! Timing model: the master clock (MCLK) runs at 21 477 272 Hz (NTSC) or
//! 21 281 370 Hz (PAL). A scanline lasts 1364 MCLK; a frame has 262 lines
//! (NTSC) or 312 lines (PAL). Every 65C816 bus access costs 6, 8 or 12 MCLK
//! depending on the address, and an internal operation costs 6; the system bus
//! counts that time, not the CPU. The APU (SPC700 at 1 024 000 Hz, one S-DSP
//! stereo sample every 32 SPC700 cycles = 32 kHz) is caught up with an integer
//! rational accumulator on every access to `$2140-$217F` and at the end of
//! every line. Per line: HDMA, then the line is drawn, then the 65C816 runs
//! for the rest of the line (H/V IRQ checked after each instruction), then the
//! APU is caught up. Output: 256x224 RGBA frames (hi-res pixel pairs are
//! averaged) and 48 kHz stereo audio.

pub mod apu;
pub mod audio;
pub mod bus;
pub mod cart;
pub mod cpu;
pub mod dma;
pub mod dsp;
pub mod dsp1;
pub mod io;
pub mod ppu;
pub mod smp;
pub mod snes;

pub use snes::{SAMPLE_RATE, Snes, SnesRegion};
