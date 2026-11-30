//! Sega Mega Drive / Genesis emulation core for NinRust.
//!
//! Timing model: the master clock (MCLK) runs at 53 693 175 Hz (NTSC) or
//! 53 203 424 Hz (PAL). The 68000 runs at MCLK/7 and the Z80 at MCLK/15. The
//! YM2612 produces one sample every 144 68000 cycles (MCLK/1008) and the PSG
//! one sample every 16 Z80 cycles. A scanline lasts 3420 MCLK; a frame has
//! 262 lines (NTSC) or 313 lines (PAL). CPUs run instruction by instruction
//! and are synchronised with the VDP once per scanline; the VDP renders each
//! active line when it starts. Output: 320x224 RGBA frames (H32 lines are
//! scaled from 256 to 320 pixels) and 48 kHz stereo audio.

pub mod audio;
pub mod bus;
pub mod cart;
pub mod io;
pub mod m68k;
pub mod md;
pub mod psg;
pub mod vdp;
pub mod ym2612;
pub mod z80;

pub use md::{MdRegion, MegaDrive, SAMPLE_RATE};
