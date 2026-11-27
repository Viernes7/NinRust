//! MBC3 real-time clock.
//!
//! The clock is driven exclusively by [`Rtc::tick`], called once per
//! normal-speed M-cycle (1_048_576 ticks = 1 emulated second). There is NO
//! wall clock: this keeps the emulator deterministic for replays and save
//! states. Consequently the clock does not advance while the emulator is
//! closed, and the `.sav` file holds cartridge RAM only (no clock data).
//!
//! Register layout (`read`/`write` index): 0 = S, 1 = M, 2 = H, 3 = DL, 4 = DH.
//! Unused bits of every register read as 0.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Ticks per emulated second.
pub const TICKS_PER_SECOND: u32 = 1_048_576;

const DH_DAY_HIGH: u8 = 0x01;
const DH_HALT: u8 = 0x40;
const DH_CARRY: u8 = 0x80;

/// Live and latched clock registers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rtc {
    ticks: u32,
    sec: u8,
    min: u8,
    hour: u8,
    day: u16,
    halt: bool,
    carry: bool,
    latched: [u8; 5],
}

impl Rtc {
    /// Creates a stopped-at-zero running clock.
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the clock by one M-cycle (no effect while halted).
    #[inline]
    pub fn tick(&mut self) {
        if self.halt {
            return;
        }
        self.ticks += 1;
        if self.ticks >= TICKS_PER_SECOND {
            self.ticks = 0;
            self.advance_second();
        }
    }

    fn advance_second(&mut self) {
        self.sec += 1;
        if self.sec < 60 {
            return;
        }
        self.sec = 0;
        self.min += 1;
        if self.min < 60 {
            return;
        }
        self.min = 0;
        self.hour += 1;
        if self.hour < 24 {
            return;
        }
        self.hour = 0;
        self.day += 1;
        if self.day > 511 {
            self.day = 0;
            self.carry = true;
        }
    }

    fn live(&self, reg: u8) -> u8 {
        match reg {
            0 => self.sec,
            1 => self.min,
            2 => self.hour,
            3 => (self.day & 0xFF) as u8,
            _ => {
                let mut v = ((self.day >> 8) & 1) as u8;
                if self.halt {
                    v |= DH_HALT;
                }
                if self.carry {
                    v |= DH_CARRY;
                }
                v
            }
        }
    }

    /// Copies the live registers into the latched ones.
    pub fn latch(&mut self) {
        for reg in 0..5u8 {
            self.latched[usize::from(reg)] = self.live(reg);
        }
    }

    /// Reads a latched register (`reg` 0-4).
    pub fn read(&self, reg: u8) -> u8 {
        self.latched.get(usize::from(reg)).copied().unwrap_or(0xFF)
    }

    /// Writes a live register (`reg` 0-4).
    pub fn write(&mut self, reg: u8, value: u8) {
        match reg {
            0 => {
                self.sec = value & 0x3F;
                self.ticks = 0;
            }
            1 => self.min = value & 0x3F,
            2 => self.hour = value & 0x1F,
            3 => self.day = (self.day & 0x100) | u16::from(value),
            _ => {
                self.day = (self.day & 0xFF) | (u16::from(value & DH_DAY_HIGH) << 8);
                self.halt = value & DH_HALT != 0;
                self.carry = value & DH_CARRY != 0;
            }
        }
    }

    /// Serialises live and latched registers plus the sub-second counter.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u32(self.ticks);
        w.write_u8(self.sec);
        w.write_u8(self.min);
        w.write_u8(self.hour);
        w.write_u16(self.day);
        w.write_bool(self.halt);
        w.write_bool(self.carry);
        w.write_bytes(&self.latched);
    }

    /// Restores the clock, sanitising out-of-range values.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ticks = r.read_u32()? % TICKS_PER_SECOND;
        self.sec = r.read_u8()? & 0x3F;
        self.min = r.read_u8()? & 0x3F;
        self.hour = r.read_u8()? & 0x1F;
        self.day = r.read_u16()? & 0x1FF;
        self.halt = r.read_bool()?;
        self.carry = r.read_bool()?;
        r.read_into(&mut self.latched)?;
        Ok(())
    }
}
