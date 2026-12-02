//! SN76489 PSG (Sega variant): three square tone channels plus a noise channel.
//!
//! The chip is clocked with the Z80 clock (MCLK/15). An internal divider of 16
//! produces one tick (and one output sample) every 16 Z80 cycles.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

#[cfg(test)]
mod tests_psg;

/// Attenuation table (2 dB per step); entry 15 is silence.
const VOLUME_TABLE: [i32; 16] = [
    32767, 26028, 20675, 16422, 13045, 10362, 8231, 6568, 5193, 4125, 3277, 2603, 2067, 1642, 1304,
    0,
];

/// Z80 cycles per PSG tick (and per output sample).
const CYCLES_PER_TICK: u32 = 16;

/// Initial LFSR value (only the highest bit set).
const LFSR_RESET: u16 = 0x8000;

/// Instrumentation counter that never takes part in state comparisons.
#[cfg(test)]
#[derive(Debug, Clone, Default)]
struct TestCounter(u64);

#[cfg(test)]
impl PartialEq for TestCounter {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[cfg(test)]
impl Eq for TestCounter {}

/// SN76489 programmable sound generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Psg {
    /// Tone periods (10 bits) for channels 0..=2.
    tone: [u16; 3],
    /// Attenuation (4 bits) for channels 0..=2 and noise (index 3).
    volume: [u8; 4],
    /// Noise control register (3 bits).
    noise: u8,
    /// Currently latched register (bits 6..4 of the latch byte).
    latch: u8,
    /// Tone down-counters.
    counter: [u16; 3],
    /// Tone output flip-flops.
    output: [bool; 3],
    /// Noise down-counter.
    noise_counter: u16,
    /// Noise flip-flop (the LFSR shifts on its rising edge).
    noise_flip: bool,
    /// 16-bit noise shift register.
    lfsr: u16,
    /// Z80 cycles accumulated towards the next tick.
    cycle_acc: u32,
    /// Generated samples (interleaved stereo) not yet drained.
    samples: Vec<i32>,
    /// Total Z80 cycles ever delivered to `clock` (test instrumentation).
    #[cfg(test)]
    clocked_total: TestCounter,
}

impl Default for Psg {
    fn default() -> Self {
        Self::new()
    }
}

impl Psg {
    /// Creates a PSG in its power-on state (all channels silent).
    pub fn new() -> Self {
        Self {
            tone: [0; 3],
            volume: [0x0F; 4],
            noise: 0,
            latch: 0,
            counter: [0; 3],
            output: [false; 3],
            noise_counter: 0,
            noise_flip: false,
            lfsr: LFSR_RESET,
            cycle_acc: 0,
            samples: Vec::new(),
            #[cfg(test)]
            clocked_total: TestCounter::default(),
        }
    }

    /// Writes a byte to the data port (latch/data format).
    pub fn write(&mut self, value: u8) {
        if value & 0x80 != 0 {
            self.latch = (value >> 4) & 7;
            let data = value & 0x0F;
            match self.latch {
                1 | 3 | 5 | 7 => self.volume[usize::from(self.latch >> 1)] = data,
                6 => self.set_noise(data),
                reg => {
                    let ch = usize::from(reg >> 1);
                    self.tone[ch] = (self.tone[ch] & 0x3F0) | u16::from(data);
                }
            }
        } else {
            let data = value & 0x3F;
            match self.latch {
                1 | 3 | 5 | 7 => self.volume[usize::from(self.latch >> 1)] = data & 0x0F,
                6 => self.set_noise(data & 0x0F),
                reg => {
                    let ch = usize::from(reg >> 1);
                    self.tone[ch] = (self.tone[ch] & 0x00F) | (u16::from(data) << 4);
                }
            }
        }
    }

    fn set_noise(&mut self, data: u8) {
        self.noise = data & 7;
        self.lfsr = LFSR_RESET;
    }

    /// Advances the chip by `z80_cycles` Z80 cycles, generating samples.
    pub fn clock(&mut self, z80_cycles: u32) {
        #[cfg(test)]
        {
            self.clocked_total.0 += u64::from(z80_cycles);
        }
        self.cycle_acc = self.cycle_acc.wrapping_add(z80_cycles);
        while self.cycle_acc >= CYCLES_PER_TICK {
            self.cycle_acc -= CYCLES_PER_TICK;
            self.tick();
            let s = self.sample();
            self.samples.push(s);
            self.samples.push(s);
        }
    }

    /// Total Z80 cycles delivered to the chip since it was created (tests only).
    #[cfg(test)]
    pub(crate) fn clocked_total(&self) -> u64 {
        self.clocked_total.0
    }

    /// Appends the pending interleaved stereo samples to `out` and clears them.
    pub fn drain(&mut self, out: &mut Vec<i32>) {
        out.append(&mut self.samples);
    }

    fn tick(&mut self) {
        for ch in 0..3 {
            if self.counter[ch] > 0 {
                self.counter[ch] -= 1;
            }
            if self.counter[ch] == 0 {
                self.counter[ch] = self.tone[ch];
                if self.tone[ch] > 1 {
                    self.output[ch] = !self.output[ch];
                }
            }
        }
        if self.noise_counter > 0 {
            self.noise_counter -= 1;
        }
        if self.noise_counter == 0 {
            self.noise_counter = match self.noise & 3 {
                0 => 0x10,
                1 => 0x20,
                2 => 0x40,
                _ => self.tone[2],
            };
            self.noise_flip = !self.noise_flip;
            if self.noise_flip {
                self.shift_lfsr();
            }
        }
    }

    fn shift_lfsr(&mut self) {
        let feedback = if self.noise & 4 != 0 {
            ((self.lfsr & 1) ^ ((self.lfsr >> 3) & 1)) & 1
        } else {
            self.lfsr & 1
        };
        self.lfsr = (self.lfsr >> 1) | (feedback << 15);
    }

    fn sample(&self) -> i32 {
        let mut sum = 0;
        for ch in 0..3 {
            let high = self.tone[ch] <= 1 || self.output[ch];
            let amp = VOLUME_TABLE[usize::from(self.volume[ch])];
            sum += if high { amp } else { -amp };
        }
        let amp = VOLUME_TABLE[usize::from(self.volume[3])];
        sum += if self.lfsr & 1 != 0 { amp } else { -amp };
        sum / 4
    }

    /// Serialises the chip state (pending samples are not saved).
    pub fn save_state(&self, w: &mut StateWriter) {
        for t in self.tone {
            w.write_u16(t);
        }
        w.write_bytes(&self.volume);
        w.write_u8(self.noise);
        w.write_u8(self.latch);
        for c in self.counter {
            w.write_u16(c);
        }
        for o in self.output {
            w.write_bool(o);
        }
        w.write_u16(self.noise_counter);
        w.write_bool(self.noise_flip);
        w.write_u16(self.lfsr);
        w.write_u32(self.cycle_acc);
    }

    /// Restores the chip state; pending samples are discarded.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        for t in &mut self.tone {
            *t = r.read_u16()? & 0x3FF;
        }
        let vol = r.read_bytes(4)?;
        for (dst, src) in self.volume.iter_mut().zip(vol) {
            *dst = src & 0x0F;
        }
        self.noise = r.read_u8()? & 7;
        self.latch = r.read_u8()? & 7;
        for c in &mut self.counter {
            *c = r.read_u16()?;
        }
        for o in &mut self.output {
            *o = r.read_bool()?;
        }
        self.noise_counter = r.read_u16()?;
        self.noise_flip = r.read_bool()?;
        self.lfsr = r.read_u16()?;
        self.cycle_acc = r.read_u32()? % CYCLES_PER_TICK;
        self.samples.clear();
        Ok(())
    }
}
