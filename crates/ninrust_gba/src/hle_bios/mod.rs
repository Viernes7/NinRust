//! High-level emulated GBA BIOS: our own ARM stub plus Rust SWI implementations.
//!
//! No Nintendo BIOS is used. Sound-driver SWIs (0x1A-0x1E, 0x20-0x24, 0x28-0x2A) are
//! no-ops, so games using the BIOS sound driver are silent. SoftReset is left to the
//! system (clear 0x03007E00..0x03007FFF, reset banked stacks, jump to the ROM).

mod affine;
mod bus;
mod copy;
mod decompress;
mod huffman;
mod math;
mod misc;
pub mod stub;
mod tables;

#[cfg(test)]
mod tests_data;
#[cfg(test)]
mod tests_math;
#[cfg(test)]
mod tests_stub;

pub use bus::HleBus;

use crate::cpu::Cpu;

/// Result of [`execute_swi`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SwiOutcome {
    /// Finished; approximate cycles consumed.
    Done { cycles: u32 },
    /// CPU should halt until an interrupt.
    Halt,
    /// CPU should stop (low power) until a keypad/cart interrupt.
    Stop,
    /// Must run as ARM code from the stub (SWI 4 and 5).
    NeedsStub,
    /// The system performs a soft reset.
    SoftReset,
    /// Unknown SWI number (treat as no-op).
    Unknown,
}

/// Run SWI `n` in Rust.
pub fn execute_swi(n: u8, cpu: &mut Cpu, bus: &mut impl HleBus) -> SwiOutcome {
    let (r0, r1, r2, r3) = (cpu.reg(0), cpu.reg(1), cpu.reg(2), cpu.reg(3));
    let cycles = match n {
        0x00 => return SwiOutcome::SoftReset,
        0x01 => misc::ram_reset(bus, r0),
        0x02 => return SwiOutcome::Halt,
        0x03 => return SwiOutcome::Stop,
        0x04 | 0x05 => return SwiOutcome::NeedsStub,
        0x06 | 0x07 => {
            let (num, den) = if n == 0x06 { (r0, r1) } else { (r1, r0) };
            let (q, r, a) = math::div(num as i32, den as i32);
            cpu.set_reg(0, q as u32);
            cpu.set_reg(1, r as u32);
            cpu.set_reg(3, a);
            100
        }
        0x08 => {
            cpu.set_reg(0, math::sqrt(r0));
            60
        }
        0x09 => {
            cpu.set_reg(0, math::arctan(r0 as i32) as u32);
            70
        }
        0x0A => {
            cpu.set_reg(0, math::arctan2(r0 as i32, r1 as i32));
            100
        }
        0x0B => copy::cpu_set(bus, r0, r1, r2),
        0x0C => copy::cpu_fast_set(bus, r0, r1, r2),
        0x0D => {
            cpu.set_reg(0, 0xBAAE_187F);
            20
        }
        0x0E => affine::bg_affine_set(bus, r0, r1, r2),
        0x0F => affine::obj_affine_set(bus, r0, r1, r2, r3),
        0x10 => misc::bit_unpack(bus, r0, r1, r2),
        0x11 => decompress::lz77(bus, r0, r1, false),
        0x12 => decompress::lz77(bus, r0, r1, true),
        0x13 => huffman::huff(bus, r0, r1),
        0x14 => decompress::rle(bus, r0, r1, false),
        0x15 => decompress::rle(bus, r0, r1, true),
        0x16 => decompress::diff8(bus, r0, r1, false),
        0x17 => decompress::diff8(bus, r0, r1, true),
        0x18 => decompress::diff16(bus, r0, r1),
        0x19 => {
            misc::sound_bias(bus, r0);
            30
        }
        0x1F => {
            cpu.set_reg(0, misc::midi_key_to_freq(bus, r0, r1, r2));
            80
        }
        0x25 => {
            cpu.set_reg(0, 1);
            20
        }
        0x1A..=0x1E | 0x20..=0x24 | 0x28..=0x2A => 20,
        _ => return SwiOutcome::Unknown,
    };
    SwiOutcome::Done { cycles }
}
