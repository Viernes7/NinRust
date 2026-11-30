//! Timers A (10 bit) and B (8 bit, x16) counted in YM2612 samples.

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Timer block with status flags.
#[derive(Clone, Debug, Default)]
pub struct Timers {
    pub(super) a_load: u16,
    pub(super) b_load: u8,
    a_cnt: u16,
    b_cnt: u16,
    b_sub: u8,
    a_run: bool,
    b_run: bool,
    a_enable: bool,
    b_enable: bool,
    pub(super) flag_a: bool,
    pub(super) flag_b: bool,
}

impl Timers {
    /// Register `$24`: timer A bits 9..=2.
    pub fn set_a_high(&mut self, v: u8) {
        self.a_load = (self.a_load & 3) | (u16::from(v) << 2);
    }

    /// Register `$25`: timer A bits 1..=0.
    pub fn set_a_low(&mut self, v: u8) {
        self.a_load = (self.a_load & !3) | u16::from(v & 3);
    }

    /// Register `$26`: timer B reload value.
    pub fn set_b(&mut self, v: u8) {
        self.b_load = v;
    }

    /// Register `$27` bits 5..=0: load, enable and flag reset.
    pub fn control(&mut self, v: u8) {
        let load_a = v & 1 != 0;
        if load_a && !self.a_run {
            self.a_cnt = self.a_load;
        }
        self.a_run = load_a;
        let load_b = v & 2 != 0;
        if load_b && !self.b_run {
            self.b_cnt = u16::from(self.b_load);
            self.b_sub = 0;
        }
        self.b_run = load_b;
        self.a_enable = v & 4 != 0;
        self.b_enable = v & 8 != 0;
        if v & 0x10 != 0 {
            self.flag_a = false;
        }
        if v & 0x20 != 0 {
            self.flag_b = false;
        }
    }

    /// Advances one sample; returns true when timer A overflowed (for CSM).
    pub fn tick(&mut self) -> bool {
        let mut overflow_a = false;
        if self.a_run {
            self.a_cnt += 1;
            if self.a_cnt >= 1024 {
                self.a_cnt = self.a_load;
                overflow_a = true;
                if self.a_enable {
                    self.flag_a = true;
                }
            }
        }
        if self.b_run {
            self.b_sub += 1;
            if self.b_sub >= 16 {
                self.b_sub = 0;
                self.b_cnt += 1;
                if self.b_cnt >= 256 {
                    self.b_cnt = u16::from(self.b_load);
                    if self.b_enable {
                        self.flag_b = true;
                    }
                }
            }
        }
        overflow_a
    }

    pub(super) fn save_state(&self, w: &mut StateWriter) {
        w.write_u16(self.a_load);
        w.write_u8(self.b_load);
        w.write_u16(self.a_cnt);
        w.write_u16(self.b_cnt);
        w.write_u8(self.b_sub);
        for b in [
            self.a_run,
            self.b_run,
            self.a_enable,
            self.b_enable,
            self.flag_a,
            self.flag_b,
        ] {
            w.write_bool(b);
        }
    }

    pub(super) fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.a_load = r.read_u16()? & 0x3FF;
        self.b_load = r.read_u8()?;
        self.a_cnt = r.read_u16()?.min(1023);
        self.b_cnt = r.read_u16()?.min(255);
        self.b_sub = r.read_u8()?.min(15);
        self.a_run = r.read_bool()?;
        self.b_run = r.read_bool()?;
        self.a_enable = r.read_bool()?;
        self.b_enable = r.read_bool()?;
        self.flag_a = r.read_bool()?;
        self.flag_b = r.read_bool()?;
        Ok(())
    }
}
