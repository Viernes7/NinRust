//! APU (2A03 audio): two pulse channels, triangle, noise, DMC, frame counter,
//! nonlinear mixer and resampling to the frontend's sample rate.

pub mod dmc;
pub mod envelope;
pub mod frame_counter;
pub mod length;
pub mod mixer;
pub mod noise;
pub mod pulse;
pub mod resampler;
pub mod sweep;
pub mod tables;
pub mod triangle;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_pal;
#[cfg(test)]
mod tests_system;

use crate::region::Region;
use dmc::Dmc;
use frame_counter::FrameCounter;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};
use noise::Noise;
use pulse::Pulse;
use resampler::Resampler;
use triangle::Triangle;

pub use crate::region::{CPU_CLOCK_NTSC, CPU_CLOCK_PAL};

/// The 2A03 audio processing unit.
#[derive(Debug, Clone)]
pub struct Apu {
    region: Region,
    pulse1: Pulse,
    pulse2: Pulse,
    triangle: Triangle,
    noise: Noise,
    dmc: Dmc,
    frame: FrameCounter,
    resampler: Resampler,
    odd: bool,
}

impl Apu {
    /// Creates an NTSC APU producing samples at `sample_rate` Hz, in its power-on state.
    pub fn new(sample_rate: u32) -> Self {
        Self::with_region(sample_rate, Region::Ntsc)
    }

    /// Creates an APU of `region` (noise and DMC tables, frame counter timing and
    /// CPU clock) producing samples at `sample_rate` Hz.
    pub fn with_region(sample_rate: u32, region: Region) -> Self {
        Self {
            region,
            pulse1: Pulse::new(true),
            pulse2: Pulse::new(false),
            triangle: Triangle::new(),
            noise: Noise::with_region(region),
            dmc: Dmc::with_region(region),
            frame: FrameCounter::with_region(region),
            resampler: Resampler::with_cpu_clock(sample_rate, region.cpu_clock()),
            odd: false,
        }
    }

    /// The timing region of this APU.
    pub fn region(&self) -> Region {
        self.region
    }

    /// Output sample rate in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.resampler.sample_rate()
    }

    /// Reset button: $4015 = 0 and the frame counter rewritten with its last value.
    pub fn reset(&mut self) {
        self.write(0x4015, 0);
        self.frame.reset(self.odd);
    }

    /// Writes an APU register ($4000-$4013, $4015, $4017); other addresses are ignored.
    pub fn write(&mut self, addr: u16, value: u8) {
        let reg = (addr & 3) as u8;
        match addr {
            0x4000..=0x4003 => self.pulse1.write_register(reg, value),
            0x4004..=0x4007 => self.pulse2.write_register(reg, value),
            0x4008..=0x400B => self.triangle.write_register(reg, value),
            0x400C..=0x400F => self.noise.write_register(reg, value),
            0x4010..=0x4013 => self.dmc.write_register(reg, value),
            0x4015 => {
                self.pulse1.set_enabled(value & 1 != 0);
                self.pulse2.set_enabled(value & 2 != 0);
                self.triangle.set_enabled(value & 4 != 0);
                self.noise.set_enabled(value & 8 != 0);
                self.dmc.set_enabled(value & 0x10 != 0);
            }
            0x4017 => self.frame.write(value, self.odd),
            _ => {}
        }
    }

    /// Reads $4015; bit 5 is returned as 0 (open bus is merged by the bus).
    /// Clears the frame IRQ flag.
    pub fn read_status(&mut self) -> u8 {
        let status = u8::from(self.pulse1.length_active())
            | (u8::from(self.pulse2.length_active()) << 1)
            | (u8::from(self.triangle.length_active()) << 2)
            | (u8::from(self.noise.length_active()) << 3)
            | (u8::from(self.dmc.active()) << 4)
            | (u8::from(self.frame.irq()) << 6)
            | (u8::from(self.dmc.irq()) << 7);
        self.frame.clear_irq();
        status
    }

    /// Advances the APU by one CPU cycle.
    pub fn tick(&mut self) {
        let ev = self.frame.tick();
        if ev.quarter {
            self.pulse1.clock_quarter();
            self.pulse2.clock_quarter();
            self.triangle.clock_quarter();
            self.noise.clock_quarter();
        }
        if ev.half {
            self.pulse1.clock_half();
            self.pulse2.clock_half();
            self.triangle.clock_half();
            self.noise.clock_half();
        }
        if self.odd {
            self.pulse1.clock_timer();
            self.pulse2.clock_timer();
        }
        self.triangle.clock_timer();
        self.noise.clock_timer();
        self.dmc.clock_timer();
        self.odd = !self.odd;
        let sample = mixer::mix(
            self.pulse1.output(),
            self.pulse2.output(),
            self.triangle.output(),
            self.noise.output(),
            self.dmc.output(),
        );
        self.resampler.push(sample);
    }

    /// Level of the IRQ line: frame IRQ or DMC IRQ.
    pub fn irq_line(&self) -> bool {
        self.frame.irq() || self.dmc.irq()
    }

    /// Address the DMC wants fetched, when its sample buffer is empty and bytes remain.
    pub fn dmc_dma_request(&self) -> Option<u16> {
        self.dmc.dma_request()
    }

    /// Delivers the byte fetched for the DMC.
    pub fn dmc_dma_complete(&mut self, value: u8) {
        self.dmc.dma_complete(value);
    }

    /// Appends interleaved stereo samples (L = R) to `out` and clears the internal buffer.
    pub fn drain_samples(&mut self, out: &mut Vec<i16>) {
        self.resampler.drain(out);
    }

    /// Serializes the APU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.pulse1.save(w);
        self.pulse2.save(w);
        self.triangle.save(w);
        self.noise.save(w);
        self.dmc.save(w);
        self.frame.save(w);
        self.resampler.save(w);
        w.write_bool(self.odd);
    }

    /// Restores the APU state; fails if the state was saved at another sample rate.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.pulse1.load_state(r)?;
        self.pulse2.load_state(r)?;
        self.triangle.load_state(r)?;
        self.noise.load_state(r)?;
        self.dmc.load_state(r)?;
        self.frame.load_state(r)?;
        self.resampler.load_state(r)?;
        self.odd = r.read_bool()?;
        Ok(())
    }
}
