//! Audio processing unit: SPC700, S-DSP, 64 KiB ARAM, ports and timers (F9.10).

mod bus;
#[cfg(test)]
mod tests_apu;
mod timer;

use crate::smp::Smp;
use bus::ApuBus;
use ninrust_core::{CoreResult, StateReader, StateWriter};

/// The APU as seen from the 65C816.
pub struct Apu {
    smp: Smp,
    bus: ApuBus,
    /// SMP cycles requested but not yet executed (negative = executed ahead).
    pending: i64,
}

impl Default for Apu {
    fn default() -> Self {
        Self::new()
    }
}

impl Apu {
    /// Creates an APU in its power-on state.
    pub fn new() -> Self {
        let mut apu = Self {
            smp: Smp::new(),
            bus: ApuBus::new(),
            pending: 0,
        };
        apu.reset();
        apu
    }

    /// Resets the APU (IPL visible, SPC700 restarted; ARAM is kept).
    pub fn reset(&mut self) {
        let aram = std::mem::replace(&mut self.bus.aram, Box::new([0; 0x10000]));
        self.bus = ApuBus::new();
        self.bus.aram = aram;
        self.smp.reset(&mut self.bus);
        self.pending = 0;
    }

    /// Reads port `0..=3` (`$2140-$2143`): what the SPC700 last wrote.
    pub fn cpu_read(&mut self, port: u8) -> u8 {
        self.bus.to_cpu[usize::from(port & 3)]
    }

    /// Writes port `0..=3` (`$2140-$2143`): what the SPC700 will read.
    pub fn cpu_write(&mut self, port: u8, value: u8) {
        self.bus.from_cpu[usize::from(port & 3)] = value;
    }

    /// Runs the SPC700, timers and DSP for `smp_cycles` SPC700 cycles.
    pub fn run(&mut self, smp_cycles: u64) {
        self.pending += i64::try_from(smp_cycles).unwrap_or(i64::MAX);
        while self.pending > 0 {
            let c = self.smp.step(&mut self.bus);
            self.bus.advance(c);
            self.pending -= i64::from(c);
        }
    }

    /// Appends the pending 48 kHz interleaved stereo samples to `out`.
    pub fn drain_audio(&mut self, out: &mut Vec<i16>) {
        self.bus.resampler.drain(out);
    }

    /// Saves the APU state.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.smp.save_state(w);
        self.bus.save(w);
        w.write_u64(self.pending as u64);
    }

    /// Loads the APU state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.smp.load_state(r)?;
        self.bus.load(r)?;
        self.pending = r.read_u64()? as i64;
        Ok(())
    }
}
