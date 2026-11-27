//! MBC3 bank registers and RTC register mapping.

use super::rtc::Rtc;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// MBC3 register state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mbc3 {
    /// Enables both RAM and RTC access.
    enabled: bool,
    rom_bank: u8,
    /// 0x00-0x07 RAM bank, 0x08-0x0C RTC register.
    select: u8,
    /// True after a 0x00 write to the latch register.
    latch_armed: bool,
    has_ram: bool,
    rtc: Option<Rtc>,
}

impl Mbc3 {
    /// Creates the mapper, with a clock when `has_rtc`.
    pub fn new(ram_size: usize, has_rtc: bool) -> Self {
        Self {
            enabled: false,
            rom_bank: 1,
            select: 0,
            latch_armed: false,
            has_ram: ram_size > 0,
            rtc: has_rtc.then(Rtc::new),
        }
    }

    /// Physical ROM offset for `addr` (0x0000-0x7FFF).
    pub fn rom_offset(&self, addr: u16) -> usize {
        let bank = if addr < 0x4000 {
            0
        } else {
            usize::from(self.rom_bank)
        };
        bank * 0x4000 + usize::from(addr & 0x3FFF)
    }

    /// Physical RAM offset for `addr`; `None` when disabled, absent or an RTC register is selected.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        if !self.enabled || !self.has_ram || self.select > 0x07 {
            return None;
        }
        Some(usize::from(self.select) * 0x2000 + usize::from(addr.wrapping_sub(0xA000) & 0x1FFF))
    }

    /// Whether RAM/RTC access is enabled.
    pub fn ram_enabled(&self) -> bool {
        self.enabled
    }

    fn selected_rtc_reg(&self) -> Option<u8> {
        (self.enabled && (0x08..=0x0C).contains(&self.select)).then(|| self.select - 0x08)
    }

    /// Latched value of the selected RTC register, if one is selected and present.
    pub fn read_rtc(&self) -> Option<u8> {
        let reg = self.selected_rtc_reg()?;
        self.rtc.as_ref().map(|rtc| rtc.read(reg))
    }

    /// Writes the selected live RTC register; returns whether it was consumed.
    pub fn write_rtc(&mut self, value: u8) -> bool {
        let Some(reg) = self.selected_rtc_reg() else {
            return false;
        };
        match self.rtc.as_mut() {
            Some(rtc) => {
                rtc.write(reg, value);
                true
            }
            None => false,
        }
    }

    /// Advances the clock by one M-cycle.
    #[inline]
    pub fn tick_rtc(&mut self) {
        if let Some(rtc) = self.rtc.as_mut() {
            rtc.tick();
        }
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.enabled = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => {
                let b = value & 0x7F;
                self.rom_bank = if b == 0 { 1 } else { b };
            }
            0x4000..=0x5FFF => self.select = value,
            0x6000..=0x7FFF => {
                if self.latch_armed && value == 0x01 {
                    if let Some(rtc) = self.rtc.as_mut() {
                        rtc.latch();
                    }
                }
                self.latch_armed = value == 0x00;
            }
            _ => {}
        }
    }

    /// Serialises the registers (and the clock when present).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.enabled);
        w.write_u8(self.rom_bank);
        w.write_u8(self.select);
        w.write_bool(self.latch_armed);
        if let Some(rtc) = &self.rtc {
            rtc.save_state(w);
        }
    }

    /// Restores the registers (and the clock when present).
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.enabled = r.read_bool()?;
        let b = r.read_u8()? & 0x7F;
        self.rom_bank = if b == 0 { 1 } else { b };
        self.select = r.read_u8()?;
        self.latch_armed = r.read_bool()?;
        if let Some(rtc) = self.rtc.as_mut() {
            rtc.load_state(r)?;
        }
        Ok(())
    }
}
