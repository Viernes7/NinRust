//! Audio processing unit (DMG): four channels, frame sequencer and mixer.
//!
//! Register access 0xFF10–0xFF3F, one M-cycle `tick`, `div_event` from the
//! timer (DIV-APU, 512 Hz) and sample draining.
//!
//! Mixing scale: each channel yields a centered DAC value in -15..=15; the
//! per-side sum is multiplied by `(volume + 1)` (1..=8) and by 64, so full
//! scale is `4 * 15 * 8 * 64 = 30720`, inside the i16 range without clipping.

mod envelope;
mod frame_sequencer;
mod length;
mod mixer;
mod noise;
mod square;
mod wave;

#[cfg(test)]
mod tests;

use ninrust_core::{CoreResult, StateReader, StateWriter};

use crate::state::read_blob_exact;
use frame_sequencer::{FrameSequencer, clocks_envelope, clocks_length, clocks_sweep};
use mixer::Mixer;
use noise::Noise;
use square::Square;
use wave::Wave;

/// Stored register count (NR10..=NR51 plus the NR52 slot).
const REGISTER_COUNT: usize = 0x17;
/// Scale applied to the per-side channel sum (see module docs).
const MIX_SCALE: i32 = 64;
/// Initial output sample buffer capacity.
const SAMPLE_CAPACITY: usize = 4096;

/// DMG audio processing unit.
#[derive(Debug, Clone)]
pub struct Apu {
    regs: [u8; REGISTER_COUNT],
    power: bool,
    ch1: Square,
    ch2: Square,
    ch3: Wave,
    ch4: Noise,
    sequencer: FrameSequencer,
    mixer: Mixer,
    sample_rate: u32,
    samples: Vec<i16>,
}

/// Read-back OR mask for register index `idx` (address - 0xFF10).
fn read_mask(idx: usize) -> u8 {
    match idx {
        0x00 => 0x80,
        0x01 | 0x06 => 0x3F,
        0x02 | 0x07 | 0x11 | 0x12 | 0x14 | 0x15 => 0x00,
        0x04 | 0x09 | 0x0E | 0x13 => 0xBF,
        0x0A => 0x7F,
        0x0C => 0x9F,
        0x16 => 0x70,
        _ => 0xFF,
    }
}

impl Apu {
    /// Creates an APU producing interleaved stereo samples at `sample_rate`,
    /// in the post-boot-ROM state (powered on, channel 1 flagged active but silent).
    pub fn new(sample_rate: u32) -> Self {
        let mut apu = Self {
            regs: [0; REGISTER_COUNT],
            power: true,
            ch1: Square::new(true),
            ch2: Square::new(false),
            ch3: Wave::new(),
            ch4: Noise::new(),
            sequencer: FrameSequencer::default(),
            mixer: Mixer::new(sample_rate),
            sample_rate,
            samples: Vec::with_capacity(SAMPLE_CAPACITY),
        };
        apu.write(0xFF24, 0x77);
        apu.write(0xFF25, 0xF3);
        apu.write(0xFF11, 0xBF);
        apu.write(0xFF12, 0xF3);
        apu.write(0xFF14, 0xBF);
        apu.ch1.envelope.volume = 0;
        apu
    }

    /// Output sample rate in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Reads an APU register or wave RAM byte (0xFF10–0xFF3F).
    pub fn read(&self, addr: u16) -> u8 {
        let idx = usize::from(addr.wrapping_sub(0xFF10));
        match idx {
            0x16 => {
                let status = u8::from(self.ch1.enabled)
                    | u8::from(self.ch2.enabled) << 1
                    | u8::from(self.ch3.enabled) << 2
                    | u8::from(self.ch4.enabled) << 3;
                0x70 | u8::from(self.power) << 7 | status
            }
            0x20..=0x2F => self.ch3.read_ram(idx - 0x20),
            0x00..=0x15 => self.regs.get(idx).copied().unwrap_or(0) | read_mask(idx),
            _ => 0xFF,
        }
    }

    /// Writes an APU register or wave RAM byte (0xFF10–0xFF3F).
    pub fn write(&mut self, addr: u16, value: u8) {
        let idx = usize::from(addr.wrapping_sub(0xFF10));
        match idx {
            0x20..=0x2F => self.ch3.write_ram(idx - 0x20, value),
            0x16 => self.write_nr52(value),
            0x00..=0x15 => self.write_register(idx, value),
            _ => {}
        }
    }

    fn write_nr52(&mut self, value: u8) {
        let on = value & 0x80 != 0;
        if on == self.power {
            return;
        }
        if on {
            self.power = true;
            self.sequencer.reset();
        } else {
            self.regs = [0; REGISTER_COUNT];
            self.ch1.power_off();
            self.ch2.power_off();
            self.ch3.power_off();
            self.ch4.power_off();
            self.power = false;
        }
    }

    fn write_register(&mut self, idx: usize, value: u8) {
        if !self.power {
            // DMG: length counters stay writable while powered off.
            match idx {
                0x01 => self.ch1.write_length(value),
                0x06 => self.ch2.write_length(value),
                0x0B => self.ch3.write_length(value),
                0x10 => self.ch4.write_length(value),
                _ => {}
            }
            return;
        }
        if matches!(idx, 0x05 | 0x0F) {
            return;
        }
        if let Some(slot) = self.regs.get_mut(idx) {
            *slot = value;
        }
        match idx {
            0x00 => self.ch1.write_nrx0(value),
            0x01 => self.ch1.write_nrx1(value),
            0x02 => self.ch1.write_nrx2(value),
            0x03 => self.ch1.write_nrx3(value),
            0x04 => self.ch1.write_nrx4(value),
            0x06 => self.ch2.write_nrx1(value),
            0x07 => self.ch2.write_nrx2(value),
            0x08 => self.ch2.write_nrx3(value),
            0x09 => self.ch2.write_nrx4(value),
            0x0A => self.ch3.write_nr30(value),
            0x0B => self.ch3.write_length(value),
            0x0C => self.ch3.write_nr32(value),
            0x0D => self.ch3.write_nr33(value),
            0x0E => self.ch3.write_nr34(value),
            0x10 => self.ch4.write_length(value),
            0x11 => self.ch4.write_nr42(value),
            0x12 => self.ch4.write_nr43(value),
            0x13 => self.ch4.write_nr44(value),
            _ => {}
        }
    }

    /// Advances one M-cycle (4 T-cycles).
    pub fn tick(&mut self) {
        if !self.power {
            self.mixer.push(0, 0, &mut self.samples);
            return;
        }
        self.ch1.clock(4);
        self.ch2.clock(4);
        self.ch3.clock(4);
        self.ch4.clock(4);
        let analog = [
            self.ch1.analog(),
            self.ch2.analog(),
            self.ch3.analog(),
            self.ch4.analog(),
        ];
        let nr50 = self.regs.get(0x14).copied().unwrap_or(0);
        let nr51 = self.regs.get(0x15).copied().unwrap_or(0);
        let (mut left, mut right) = (0, 0);
        for (i, a) in analog.iter().enumerate() {
            if nr51 & (0x10 << i) != 0 {
                left += a;
            }
            if nr51 & (1 << i) != 0 {
                right += a;
            }
        }
        let left_volume = i32::from((nr50 >> 4) & 7) + 1;
        let right_volume = i32::from(nr50 & 7) + 1;
        self.mixer.push(
            left * left_volume * MIX_SCALE,
            right * right_volume * MIX_SCALE,
            &mut self.samples,
        );
    }

    /// Called by the timer on each falling edge of DIV bit 4 (512 Hz frame sequencer step).
    pub fn div_event(&mut self) {
        if !self.power {
            return;
        }
        let step = self.sequencer.next_step();
        if clocks_length(step) {
            self.ch1.clock_length();
            self.ch2.clock_length();
            self.ch3.clock_length();
            self.ch4.clock_length();
        }
        if clocks_sweep(step) {
            self.ch1.clock_sweep();
        }
        if clocks_envelope(step) {
            self.ch1.clock_envelope();
            self.ch2.clock_envelope();
            self.ch4.clock_envelope();
        }
    }

    /// Appends the interleaved stereo samples produced since the last call.
    pub fn drain_samples(&mut self, out: &mut Vec<i16>) {
        out.append(&mut self.samples);
    }

    /// Serializes the APU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.regs);
        w.write_bool(self.power);
        w.write_u8(self.sequencer.step);
        self.ch1.save(w);
        self.ch2.save(w);
        self.ch3.save(w);
        self.ch4.save(w);
        self.mixer.save(w);
    }

    /// Restores the APU state; pending samples are discarded.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        read_blob_exact(r, &mut self.regs)?;
        self.power = r.read_bool()?;
        self.sequencer.step = r.read_u8()? & 7;
        self.ch1.load(r)?;
        self.ch2.load(r)?;
        self.ch3.load(r)?;
        self.ch4.load(r)?;
        self.mixer.load(r)?;
        self.samples.clear();
        Ok(())
    }
}
