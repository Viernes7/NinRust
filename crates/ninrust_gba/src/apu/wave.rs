//! Channel 3: programmable 4-bit wave channel with two 16-byte banks.

use super::length::Length;
use super::timer;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Read-back masks of the six register bytes (L lo, -, length, volume, freq lo, freq hi).
const READ_MASK: [u8; 6] = [0xE0, 0, 0, 0xE0, 0, 0x40];

/// Wave channel.
pub(super) struct Wave {
    regs: [u8; 6],
    /// Wave RAM banks.
    pub(super) ram: [[u8; 16]; 2],
    length: Length,
    freq: u16,
    active: bool,
    timer: u32,
    pos: u8,
}

impl Wave {
    pub(super) fn new() -> Self {
        Self {
            regs: [0; 6],
            ram: [[0; 16]; 2],
            length: Length::default(),
            freq: 0,
            active: false,
            timer: 8,
            pos: 0,
        }
    }

    /// Power-off reset (wave RAM is preserved).
    pub(super) fn reset(&mut self) {
        let ram = self.ram;
        *self = Self::new();
        self.ram = ram;
    }

    pub(super) fn active(&self) -> bool {
        self.active
    }

    /// Bank selected for playback (SOUND3CNT_L bit 6); the CPU sees the other one.
    pub(super) fn play_bank(&self) -> usize {
        usize::from(self.regs[0] >> 6 & 1)
    }

    fn dim64(&self) -> bool {
        self.regs[0] & 0x20 != 0
    }

    fn dac_on(&self) -> bool {
        self.regs[0] & 0x80 != 0
    }

    fn period(&self) -> u32 {
        (2048 - u32::from(self.freq)) * 8
    }

    /// Reads register byte `rel` (0..=5).
    pub(super) fn read(&self, rel: usize) -> u8 {
        self.regs[rel] & READ_MASK[rel]
    }

    /// Writes register byte `rel` (0..=5).
    pub(super) fn write(&mut self, rel: usize, v: u8) {
        self.regs[rel] = v;
        match rel {
            0 if !self.dac_on() => self.active = false,
            2 => self.length.load(u16::from(v), 256),
            4 => self.freq = (self.freq & 0x700) | u16::from(v),
            5 => {
                self.freq = (self.freq & 0xFF) | (u16::from(v & 7) << 8);
                self.length.enabled = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.active = self.dac_on();
                    self.length.trigger(256);
                    self.timer = self.period();
                    self.pos = 0;
                }
            }
            _ => {}
        }
    }

    /// Advances the sample timer by `cycles` CPU cycles.
    pub(super) fn advance(&mut self, cycles: u32) {
        if self.active {
            let period = self.period();
            let steps = timer::advance(&mut self.timer, period, cycles);
            let len = if self.dim64() { 64 } else { 32 };
            self.pos = ((u32::from(self.pos) + steps) % len) as u8;
        }
    }

    pub(super) fn clock_length(&mut self) {
        if self.length.clock() {
            self.active = false;
        }
    }

    /// Current output 0..=15.
    pub(super) fn output(&self) -> u8 {
        if !self.active {
            return 0;
        }
        let pos = usize::from(self.pos);
        let (bank, idx) = if self.dim64() {
            (pos / 32, pos % 32)
        } else {
            (self.play_bank(), pos % 32)
        };
        let byte = self.ram[bank][idx / 2];
        let sample = if idx & 1 == 0 { byte >> 4 } else { byte & 15 };
        if self.regs[3] & 0x80 != 0 {
            return sample * 3 / 4;
        }
        match (self.regs[3] >> 5) & 3 {
            0 => 0,
            1 => sample,
            2 => sample >> 1,
            _ => sample >> 2,
        }
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&self.regs);
        w.write_bytes(&self.ram[0]);
        w.write_bytes(&self.ram[1]);
        self.length.save(w);
        w.write_u16(self.freq);
        w.write_bool(self.active);
        w.write_u32(self.timer);
        w.write_u8(self.pos);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.regs)?;
        r.read_into(&mut self.ram[0])?;
        r.read_into(&mut self.ram[1])?;
        self.length.load_state(r)?;
        self.freq = r.read_u16()? & 0x7FF;
        self.active = r.read_bool()?;
        self.timer = r.read_u32()?.clamp(1, 2048 * 8);
        self.pos = r.read_u8()? & 63;
        Ok(())
    }
}
