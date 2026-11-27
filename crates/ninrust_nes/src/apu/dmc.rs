//! Delta modulation channel (DMC).

use super::tables::{DMC_RATES, DMC_RATES_PAL, dmc_rates, table_index};
use crate::region::Region;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// DMC channel ($4010-$4013) with its sample reader and output unit.
#[derive(Debug, Clone)]
pub struct Dmc {
    rates: &'static [u16; 16],
    irq_enabled: bool,
    looping: bool,
    period: u16,
    timer: u16,
    level: u8,
    sample_address: u16,
    sample_length: u16,
    current_address: u16,
    bytes_remaining: u16,
    buffer: Option<u8>,
    shift: u8,
    bits_remaining: u8,
    silence: bool,
    irq: bool,
}

impl Default for Dmc {
    fn default() -> Self {
        Self::new()
    }
}

impl Dmc {
    /// Creates an idle NTSC DMC channel.
    pub fn new() -> Self {
        Self::with_region(Region::Ntsc)
    }

    /// Creates an idle DMC channel using the rate table of `region`.
    pub fn with_region(region: Region) -> Self {
        let rates = dmc_rates(region);
        Self {
            rates,
            irq_enabled: false,
            looping: false,
            period: rates[0],
            timer: rates[0] - 1,
            level: 0,
            sample_address: 0xC000,
            sample_length: 1,
            current_address: 0xC000,
            bytes_remaining: 0,
            buffer: None,
            shift: 0,
            bits_remaining: 8,
            silence: true,
            irq: false,
        }
    }

    /// Writes register `reg` (0-3) of the channel.
    pub fn write_register(&mut self, reg: u8, value: u8) {
        match reg & 3 {
            0 => {
                self.irq_enabled = value & 0x80 != 0;
                self.looping = value & 0x40 != 0;
                self.period = self.rates[usize::from(value & 0x0F)];
                if !self.irq_enabled {
                    self.irq = false;
                }
            }
            1 => self.level = value & 0x7F,
            2 => self.sample_address = 0xC000 + u16::from(value) * 64,
            _ => self.sample_length = u16::from(value) * 16 + 1,
        }
    }

    /// Applies the DMC part of a $4015 write.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.irq = false;
        if !enabled {
            self.bytes_remaining = 0;
        } else if self.bytes_remaining == 0 {
            self.restart();
        }
    }

    fn restart(&mut self) {
        self.current_address = self.sample_address;
        self.bytes_remaining = self.sample_length;
    }

    /// True while sample bytes remain (status bit 4).
    pub fn active(&self) -> bool {
        self.bytes_remaining > 0
    }

    /// DMC interrupt flag.
    pub fn irq(&self) -> bool {
        self.irq
    }

    /// Current 7-bit output level.
    pub fn output(&self) -> u8 {
        self.level
    }

    /// Address to fetch when the sample buffer is empty and bytes remain.
    pub fn dma_request(&self) -> Option<u16> {
        if self.buffer.is_none() && self.bytes_remaining > 0 {
            Some(self.current_address)
        } else {
            None
        }
    }

    /// Delivers the fetched sample byte.
    pub fn dma_complete(&mut self, value: u8) {
        self.buffer = Some(value);
        self.current_address = if self.current_address == 0xFFFF {
            0x8000
        } else {
            self.current_address + 1
        };
        self.bytes_remaining = self.bytes_remaining.saturating_sub(1);
        if self.bytes_remaining == 0 {
            if self.looping {
                self.restart();
            } else if self.irq_enabled {
                self.irq = true;
            }
        }
    }

    /// Timer clock; call every CPU cycle.
    pub fn clock_timer(&mut self) {
        if self.timer > 0 {
            self.timer -= 1;
            return;
        }
        self.timer = self.period - 1;
        if !self.silence {
            if self.shift & 1 != 0 {
                if self.level <= 125 {
                    self.level += 2;
                }
            } else if self.level >= 2 {
                self.level -= 2;
            }
        }
        self.shift >>= 1;
        self.bits_remaining -= 1;
        if self.bits_remaining == 0 {
            self.bits_remaining = 8;
            match self.buffer.take() {
                Some(byte) => {
                    self.shift = byte;
                    self.silence = false;
                }
                None => self.silence = true,
            }
        }
    }

    /// Serializes the channel.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_bool(self.irq_enabled);
        w.write_bool(self.looping);
        w.write_u16(self.period);
        w.write_u16(self.timer);
        w.write_u8(self.level);
        w.write_u16(self.sample_address);
        w.write_u16(self.sample_length);
        w.write_u16(self.current_address);
        w.write_u16(self.bytes_remaining);
        w.write_bool(self.buffer.is_some());
        w.write_u8(self.buffer.unwrap_or(0));
        w.write_u8(self.shift);
        w.write_u8(self.bits_remaining);
        w.write_bool(self.silence);
        w.write_bool(self.irq);
    }

    /// Restores the channel.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.irq_enabled = r.read_bool()?;
        self.looping = r.read_bool()?;
        let period = r.read_u16()?;
        // A state saved in the other region keeps its rate index.
        let other = if std::ptr::eq(self.rates, &DMC_RATES) {
            &DMC_RATES_PAL
        } else {
            &DMC_RATES
        };
        self.period = self.rates[table_index(self.rates, other, period)];
        self.timer = r.read_u16()?.min(self.period - 1);
        self.level = r.read_u8()? & 0x7F;
        self.sample_address = r.read_u16()?;
        self.sample_length = r.read_u16()?;
        self.current_address = r.read_u16()?;
        self.bytes_remaining = r.read_u16()?;
        let has_buffer = r.read_bool()?;
        let byte = r.read_u8()?;
        self.buffer = has_buffer.then_some(byte);
        self.shift = r.read_u8()?;
        self.bits_remaining = r.read_u8()?.clamp(1, 8);
        self.silence = r.read_bool()?;
        self.irq = r.read_bool()?;
        Ok(())
    }
}
