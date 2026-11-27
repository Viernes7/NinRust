//! Pulse (square) channel.

use super::envelope::Envelope;
use super::length::LengthCounter;
use super::sweep::Sweep;
use super::tables::DUTY_SEQUENCES;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// One pulse channel ($4000-$4003 or $4004-$4007).
#[derive(Debug, Clone)]
pub struct Pulse {
    envelope: Envelope,
    length: LengthCounter,
    sweep: Sweep,
    duty: u8,
    period: u16,
    timer: u16,
    position: u8,
}

impl Pulse {
    /// Creates a pulse channel; `ones_complement` is true for pulse 1.
    pub fn new(ones_complement: bool) -> Self {
        Self {
            envelope: Envelope::new(),
            length: LengthCounter::new(),
            sweep: Sweep::new(ones_complement),
            duty: 0,
            period: 0,
            timer: 0,
            position: 0,
        }
    }

    /// Writes register `reg` (0-3) of the channel.
    pub fn write_register(&mut self, reg: u8, value: u8) {
        match reg & 3 {
            0 => {
                self.duty = value >> 6;
                self.length.set_halt(value & 0x20 != 0);
                self.envelope.write_control(value);
            }
            1 => self.sweep.write(value),
            2 => self.period = (self.period & 0x700) | u16::from(value),
            _ => {
                self.period = (self.period & 0xFF) | (u16::from(value & 7) << 8);
                self.length.load(value >> 3);
                self.envelope.restart();
                self.position = 0;
            }
        }
    }

    /// Enables or disables the channel through $4015.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.length.set_enabled(enabled);
    }

    /// True when the length counter is non-zero.
    pub fn length_active(&self) -> bool {
        self.length.is_active()
    }

    /// Current 11-bit timer period (sweep may change it).
    pub fn period(&self) -> u16 {
        self.period
    }

    /// Timer clock; call every second CPU cycle.
    pub fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            self.position = (self.position + 1) & 7;
        } else {
            self.timer -= 1;
        }
    }

    /// Quarter-frame clock (envelope).
    pub fn clock_quarter(&mut self) {
        self.envelope.clock();
    }

    /// Half-frame clock (length counter and sweep).
    pub fn clock_half(&mut self) {
        self.length.clock();
        self.sweep.clock(&mut self.period);
    }

    /// Channel output (0-15).
    pub fn output(&self) -> u8 {
        let high = DUTY_SEQUENCES[usize::from(self.duty & 3)][usize::from(self.position & 7)] != 0;
        if !high || !self.length.is_active() || self.sweep.mutes(self.period) {
            0
        } else {
            self.envelope.output()
        }
    }

    /// Serializes the channel.
    pub fn save(&self, w: &mut StateWriter) {
        self.envelope.save(w);
        self.length.save(w);
        self.sweep.save(w);
        w.write_u8(self.duty);
        w.write_u16(self.period);
        w.write_u16(self.timer);
        w.write_u8(self.position);
    }

    /// Restores the channel.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.envelope.load_state(r)?;
        self.length.load_state(r)?;
        self.sweep.load_state(r)?;
        self.duty = r.read_u8()? & 3;
        self.period = r.read_u16()? & 0x7FF;
        self.timer = r.read_u16()? & 0x7FF;
        self.position = r.read_u8()? & 7;
        Ok(())
    }
}
