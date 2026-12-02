//! HuC1 (Hudson) bank registers with an infrared transceiver mode.
//!
//! Unlike other controllers the RAM has no enable gate: register 0x0000-0x1FFF
//! only switches A000-BFFF between RAM mode and infrared mode.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Value read from the infrared sensor when no light is received.
const IR_NO_LIGHT: u8 = 0xC0;

/// HuC1 register state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Huc1 {
    ir_mode: bool,
    ir_led: bool,
    rom_bank: u8,
    ram_bank: u8,
    has_ram: bool,
}

impl Huc1 {
    /// Creates the mapper in RAM mode with ROM bank 1.
    pub fn new(ram_size: usize) -> Self {
        Self {
            ir_mode: false,
            ir_led: false,
            rom_bank: 1,
            ram_bank: 0,
            has_ram: ram_size > 0,
        }
    }

    /// Physical ROM offset for `addr`.
    pub fn rom_offset(&self, addr: u16) -> usize {
        let bank = if addr < 0x4000 {
            0
        } else {
            usize::from(self.rom_bank)
        };
        bank * 0x4000 + usize::from(addr & 0x3FFF)
    }

    /// Physical RAM offset; never gated by an enable flag, `None` without RAM.
    pub fn ram_offset(&self, addr: u16) -> Option<usize> {
        if !self.has_ram {
            return None;
        }
        Some(usize::from(self.ram_bank) * 0x2000 + usize::from(addr.wrapping_sub(0xA000) & 0x1FFF))
    }

    /// RAM has no enable gate, so it is always reported as enabled.
    pub fn ram_enabled(&self) -> bool {
        true
    }

    /// Whether the LED emitter bit is currently set.
    pub fn ir_led(&self) -> bool {
        self.ir_led
    }

    /// Infrared-mode read at A000-BFFF; `None` in RAM mode.
    pub fn io_read(&self, _addr: u16) -> Option<u8> {
        self.ir_mode.then_some(IR_NO_LIGHT)
    }

    /// Infrared-mode write at A000-BFFF; bit 0 drives the LED.
    pub fn io_write(&mut self, _addr: u16, value: u8) -> bool {
        if self.ir_mode {
            self.ir_led = value & 1 != 0;
        }
        self.ir_mode
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.ir_mode = value & 0x0F == 0x0E,
            0x2000..=0x3FFF => {
                let bank = value & 0x3F;
                self.rom_bank = if bank == 0 { 1 } else { bank };
            }
            0x4000..=0x5FFF => self.ram_bank = value & 0x03,
            _ => {}
        }
    }

    /// Serialises the registers.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.ir_mode);
        w.write_bool(self.ir_led);
        w.write_u8(self.rom_bank);
        w.write_u8(self.ram_bank);
    }

    /// Restores the registers.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.ir_mode = r.read_bool()?;
        self.ir_led = r.read_bool()?;
        let bank = r.read_u8()? & 0x3F;
        self.rom_bank = if bank == 0 { 1 } else { bank };
        self.ram_bank = r.read_u8()? & 0x03;
        Ok(())
    }
}
