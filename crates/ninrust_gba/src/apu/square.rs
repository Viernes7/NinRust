//! Square channels 1 (with sweep) and 2.

use super::envelope::Envelope;
use super::length::Length;
use super::sweep::Sweep;
use super::timer;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Duty waveforms indexed by duty then step (12.5%, 25%, 50%, 75%).
const DUTY: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];
/// Read-back masks of the six register bytes (sweep, -, duty/length, envelope, freq lo, freq hi).
const READ_MASK: [u8; 6] = [0x7F, 0, 0xC0, 0xFF, 0, 0x40];

/// A square-wave channel; channel 1 has the sweep unit enabled.
pub(super) struct Square {
    regs: [u8; 6],
    has_sweep: bool,
    sweep: Sweep,
    env: Envelope,
    length: Length,
    freq: u16,
    active: bool,
    timer: u32,
    step: u8,
}

impl Square {
    pub(super) fn new(has_sweep: bool) -> Self {
        Self {
            regs: [0; 6],
            has_sweep,
            sweep: Sweep::default(),
            env: Envelope::default(),
            length: Length::default(),
            freq: 0,
            active: false,
            timer: 16,
            step: 0,
        }
    }

    /// Power-off reset.
    pub(super) fn reset(&mut self) {
        *self = Self::new(self.has_sweep);
    }

    pub(super) fn active(&self) -> bool {
        self.active
    }

    fn period(&self) -> u32 {
        (2048 - u32::from(self.freq)) * 16
    }

    /// Reads register byte `rel` (0..=5).
    pub(super) fn read(&self, rel: usize) -> u8 {
        self.regs[rel] & READ_MASK[rel]
    }

    /// Writes register byte `rel` (0..=5).
    pub(super) fn write(&mut self, rel: usize, v: u8) {
        self.regs[rel] = v;
        match rel {
            0 if self.has_sweep => self.sweep.write(v),
            2 => self.length.load(u16::from(v & 0x3F), 64),
            3 => {
                self.env.write(v);
                if !self.env.dac_on() {
                    self.active = false;
                }
            }
            4 => self.freq = (self.freq & 0x700) | u16::from(v),
            5 => {
                self.freq = (self.freq & 0xFF) | (u16::from(v & 7) << 8);
                self.length.enabled = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.trigger();
                }
            }
            _ => {}
        }
    }

    fn trigger(&mut self) {
        self.active = self.env.dac_on();
        self.length.trigger(64);
        self.timer = self.period();
        self.env.trigger();
        if self.has_sweep && self.sweep.trigger(self.freq) {
            self.active = false;
        }
    }

    /// Advances the frequency timer by `cycles` CPU cycles.
    pub(super) fn advance(&mut self, cycles: u32) {
        if self.active {
            let period = self.period();
            let steps = timer::advance(&mut self.timer, period, cycles);
            self.step = ((u32::from(self.step) + steps) & 7) as u8;
        }
    }

    pub(super) fn clock_length(&mut self) {
        if self.length.clock() {
            self.active = false;
        }
    }

    pub(super) fn clock_sweep(&mut self) {
        if self.has_sweep && self.active && self.sweep.clock(&mut self.freq) {
            self.active = false;
        }
    }

    pub(super) fn clock_envelope(&mut self) {
        self.env.clock();
    }

    /// Current output 0..=15.
    pub(super) fn output(&self) -> u8 {
        if !self.active {
            return 0;
        }
        let duty = usize::from(self.regs[2] >> 6);
        DUTY[duty][usize::from(self.step)] * self.env.volume()
    }

    pub(super) fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&self.regs);
        self.sweep.save(w);
        self.env.save(w);
        self.length.save(w);
        w.write_u16(self.freq);
        w.write_bool(self.active);
        w.write_u32(self.timer);
        w.write_u8(self.step);
    }

    pub(super) fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        r.read_into(&mut self.regs)?;
        self.sweep.load(r)?;
        self.env.load(r)?;
        self.length.load_state(r)?;
        self.freq = r.read_u16()? & 0x7FF;
        self.active = r.read_bool()?;
        self.timer = r.read_u32()?.clamp(1, 2048 * 16);
        self.step = r.read_u8()? & 7;
        Ok(())
    }
}
