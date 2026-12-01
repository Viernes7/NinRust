//! SPC700 bus: ARAM, `$F0-$FF` registers, ports and timers.

use super::timer::Timer;
use crate::audio::Resampler;
use crate::dsp::Dsp;
use crate::smp::bus::SmpBus;
use crate::smp::ipl::IPL_ROM;
use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Everything the SPC700 can address, except the SPC700 itself.
pub(super) struct ApuBus {
    pub(super) aram: Box<[u8; 0x10000]>,
    pub(super) dsp: Dsp,
    pub(super) resampler: Resampler,
    pub(super) timers: [Timer; 3],
    pub(super) control: u8,
    pub(super) test: u8,
    pub(super) dsp_addr: u8,
    pub(super) from_cpu: [u8; 4],
    pub(super) to_cpu: [u8; 4],
    pub(super) ram_f8: [u8; 2],
    /// Cycles accumulated towards the next DSP sample.
    pub(super) dsp_phase: u32,
}

impl ApuBus {
    pub(super) fn new() -> Self {
        Self {
            aram: Box::new([0; 0x10000]),
            dsp: Dsp::new(),
            resampler: Resampler::new(32_000, 48_000),
            timers: [Timer::new(128), Timer::new(128), Timer::new(16)],
            control: 0x80,
            test: 0,
            dsp_addr: 0,
            from_cpu: [0; 4],
            to_cpu: [0; 4],
            ram_f8: [0; 2],
            dsp_phase: 0,
        }
    }

    /// Advances timers and the DSP by `cycles` SMP cycles.
    pub(super) fn advance(&mut self, cycles: u32) {
        for t in &mut self.timers {
            t.advance(cycles);
        }
        self.dsp_phase += cycles;
        while self.dsp_phase >= 32 {
            self.dsp_phase -= 32;
            let frame = self.dsp.sample(&mut self.aram);
            self.resampler.push(frame);
        }
    }

    fn write_control(&mut self, v: u8) {
        for (i, t) in self.timers.iter_mut().enumerate() {
            t.set_enabled(v & (1 << i) != 0);
        }
        if v & 0x10 != 0 {
            self.from_cpu[0] = 0;
            self.from_cpu[1] = 0;
        }
        if v & 0x20 != 0 {
            self.from_cpu[2] = 0;
            self.from_cpu[3] = 0;
        }
        self.control = v;
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&self.aram[..]);
        self.dsp.save_state(w);
        self.resampler.save_state(w);
        for t in &self.timers {
            t.save(w);
        }
        for v in [self.control, self.test, self.dsp_addr] {
            w.write_u8(v);
        }
        w.write_bytes(&self.from_cpu);
        w.write_bytes(&self.to_cpu);
        w.write_bytes(&self.ram_f8);
        w.write_u32(self.dsp_phase);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.aram[..])?;
        self.dsp.load_state(r)?;
        self.resampler.load_state(r)?;
        for t in &mut self.timers {
            t.load(r)?;
        }
        self.control = r.read_u8()?;
        self.test = r.read_u8()?;
        self.dsp_addr = r.read_u8()?;
        r.read_into(&mut self.from_cpu)?;
        r.read_into(&mut self.to_cpu)?;
        r.read_into(&mut self.ram_f8)?;
        self.dsp_phase = r.read_u32()?;
        Ok(())
    }
}

impl SmpBus for ApuBus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0xF0 | 0xF1 => 0,
            0xF2 => self.dsp_addr,
            0xF3 => self.dsp.read(self.dsp_addr),
            0xF4..=0xF7 => self.from_cpu[usize::from(addr - 0xF4)],
            0xF8 | 0xF9 => self.ram_f8[usize::from(addr - 0xF8)],
            0xFA..=0xFC => 0,
            0xFD..=0xFF => self.timers[usize::from(addr - 0xFD)].take_counter(),
            0xFFC0..=0xFFFF if self.control & 0x80 != 0 => IPL_ROM[usize::from(addr - 0xFFC0)],
            _ => self.aram[usize::from(addr)],
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0xF0 => self.test = value,
            0xF1 => self.write_control(value),
            0xF2 => self.dsp_addr = value,
            0xF3 => self.dsp.write(self.dsp_addr, value),
            0xF4..=0xF7 => self.to_cpu[usize::from(addr - 0xF4)] = value,
            0xF8 | 0xF9 => self.ram_f8[usize::from(addr - 0xF8)] = value,
            0xFA..=0xFC => self.timers[usize::from(addr - 0xFA)].target = value,
            _ => {}
        }
        // Writes always reach the underlying RAM (including under the registers/IPL).
        self.aram[usize::from(addr)] = value;
    }

    fn idle(&mut self) {}
}
