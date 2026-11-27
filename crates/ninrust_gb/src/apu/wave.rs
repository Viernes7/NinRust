//! Wave channel (channel 3).
//!
//! Wave RAM is accessed directly even while the channel plays (the DMG
//! playing-position access quirk is not emulated).

use ninrust_core::{CoreResult, StateReader, StateWriter};

use super::length::Length;

/// Wave channel with its 16-byte wave RAM.
#[derive(Debug, Clone)]
pub(super) struct Wave {
    /// Channel status flag (NR52 bit).
    pub enabled: bool,
    dac: bool,
    /// Length counter.
    pub length: Length,
    volume_code: u8,
    freq: u16,
    timer: i32,
    pos: u8,
    ram: [u8; 16],
}

impl Wave {
    /// Creates a silent channel with cleared wave RAM.
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac: false,
            length: Length::new(256),
            volume_code: 0,
            freq: 0,
            timer: 0,
            pos: 0,
            ram: [0; 16],
        }
    }

    /// Power-off reset: keeps wave RAM and the length counter.
    pub fn power_off(&mut self) {
        let counter = self.length.counter;
        let ram = self.ram;
        *self = Self::new();
        self.length.counter = counter;
        self.ram = ram;
    }

    /// Reads a wave RAM byte (`index` 0..=15).
    pub fn read_ram(&self, index: usize) -> u8 {
        self.ram.get(index).copied().unwrap_or(0xFF)
    }

    /// Writes a wave RAM byte (`index` 0..=15).
    pub fn write_ram(&mut self, index: usize, v: u8) {
        if let Some(b) = self.ram.get_mut(index) {
            *b = v;
        }
    }

    /// NR30 write: DAC power.
    pub fn write_nr30(&mut self, v: u8) {
        self.dac = v & 0x80 != 0;
        if !self.dac {
            self.enabled = false;
        }
    }

    /// NR31 write: length load (also allowed while powered off).
    pub fn write_length(&mut self, v: u8) {
        self.length.load_value(v);
    }

    /// NR32 write: output level code.
    pub fn write_nr32(&mut self, v: u8) {
        self.volume_code = (v >> 5) & 3;
    }

    /// NR33 write: frequency low byte.
    pub fn write_nr33(&mut self, v: u8) {
        self.freq = (self.freq & 0x700) | u16::from(v);
    }

    /// NR34 write: frequency high bits, length enable and trigger.
    pub fn write_nr34(&mut self, v: u8) {
        self.freq = (self.freq & 0xFF) | (u16::from(v & 7) << 8);
        self.length.enabled = v & 0x40 != 0;
        if v & 0x80 != 0 {
            self.enabled = self.dac;
            self.length.trigger();
            self.timer = self.period();
            self.pos = 0;
        }
    }

    fn period(&self) -> i32 {
        (2048 - i32::from(self.freq & 0x7FF)) * 2
    }

    /// Advances the frequency timer by `t_cycles`.
    pub fn clock(&mut self, t_cycles: i32) {
        self.timer -= t_cycles;
        while self.timer <= 0 {
            self.timer += self.period();
            self.pos = (self.pos + 1) & 31;
        }
    }

    /// Length clock (frame sequencer).
    pub fn clock_length(&mut self) {
        if self.length.clock() {
            self.enabled = false;
        }
    }

    /// Digital output 0..=15 after the volume shift.
    pub fn output(&self) -> u8 {
        if !self.enabled {
            return 0;
        }
        let byte = self.read_ram(usize::from(self.pos >> 1));
        let sample = if self.pos & 1 == 0 {
            byte >> 4
        } else {
            byte & 0x0F
        };
        let shift = match self.volume_code {
            0 => 4,
            1 => 0,
            2 => 1,
            _ => 2,
        };
        sample >> shift
    }

    /// Centered DAC output (-15..=15); 0 when the DAC is off.
    pub fn analog(&self) -> i32 {
        if self.dac {
            i32::from(self.output()) * 2 - 15
        } else {
            0
        }
    }

    /// Serializes the channel (including wave RAM).
    pub fn save(&self, w: &mut StateWriter) {
        w.write_bool(self.enabled);
        w.write_bool(self.dac);
        self.length.save(w);
        w.write_u8(self.volume_code);
        w.write_u16(self.freq);
        w.write_i32(self.timer);
        w.write_u8(self.pos);
        w.write_bytes(&self.ram);
    }

    /// Restores the channel.
    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        self.dac = r.read_bool()?;
        self.length.load(r)?;
        self.volume_code = r.read_u8()? & 3;
        self.freq = r.read_u16()? & 0x7FF;
        self.timer = r.read_i32()?.clamp(-8192, 8192);
        self.pos = r.read_u8()? & 31;
        r.read_into(&mut self.ram)?;
        Ok(())
    }
}
