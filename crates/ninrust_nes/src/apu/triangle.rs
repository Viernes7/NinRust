//! Triangle channel.

use super::length::LengthCounter;
use super::tables::TRIANGLE_SEQUENCE;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Triangle channel ($4008-$400B).
#[derive(Debug, Clone, Default)]
pub struct Triangle {
    length: LengthCounter,
    period: u16,
    timer: u16,
    position: u8,
    control: bool,
    linear_reload: u8,
    linear: u8,
    reload_flag: bool,
}

impl Triangle {
    /// Creates a silent triangle channel.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes register `reg` (0, 2 or 3) of the channel.
    pub fn write_register(&mut self, reg: u8, value: u8) {
        match reg & 3 {
            0 => {
                self.control = value & 0x80 != 0;
                self.length.set_halt(self.control);
                self.linear_reload = value & 0x7F;
            }
            2 => self.period = (self.period & 0x700) | u16::from(value),
            3 => {
                self.period = (self.period & 0xFF) | (u16::from(value & 7) << 8);
                self.length.load(value >> 3);
                self.reload_flag = true;
            }
            _ => {}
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

    /// Current position in the 32-step sequence.
    pub fn position(&self) -> u8 {
        self.position
    }

    /// Timer clock; call every CPU cycle.
    pub fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            if self.length.is_active() && self.linear > 0 {
                self.position = (self.position + 1) & 31;
            }
        } else {
            self.timer -= 1;
        }
    }

    /// Quarter-frame clock (linear counter).
    pub fn clock_quarter(&mut self) {
        if self.reload_flag {
            self.linear = self.linear_reload;
        } else if self.linear > 0 {
            self.linear -= 1;
        }
        if !self.control {
            self.reload_flag = false;
        }
    }

    /// Half-frame clock (length counter).
    pub fn clock_half(&mut self) {
        self.length.clock();
    }

    /// Channel output (0-15); constant for ultrasonic periods.
    pub fn output(&self) -> u8 {
        if self.period < 2 {
            7
        } else {
            TRIANGLE_SEQUENCE[usize::from(self.position & 31)]
        }
    }

    /// Serializes the channel.
    pub fn save(&self, w: &mut StateWriter) {
        self.length.save(w);
        w.write_u16(self.period);
        w.write_u16(self.timer);
        w.write_u8(self.position);
        w.write_bool(self.control);
        w.write_u8(self.linear_reload);
        w.write_u8(self.linear);
        w.write_bool(self.reload_flag);
    }

    /// Restores the channel.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.length.load_state(r)?;
        self.period = r.read_u16()? & 0x7FF;
        self.timer = r.read_u16()? & 0x7FF;
        self.position = r.read_u8()? & 31;
        self.control = r.read_bool()?;
        self.linear_reload = r.read_u8()? & 0x7F;
        self.linear = r.read_u8()? & 0x7F;
        self.reload_flag = r.read_bool()?;
        Ok(())
    }
}
