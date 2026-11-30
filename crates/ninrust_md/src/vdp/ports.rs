//! Control and data ports.

use super::Vdp;

impl Vdp {
    /// Writes a 16-bit word to the control port.
    pub fn write_control(&mut self, value: u16) {
        if self.pending {
            self.pending = false;
            self.code = (self.code & 0x03) | ((value >> 2) & 0x3C) as u8;
            self.addr = (self.addr & 0x3FFF) | ((value & 3) << 14);
            if self.code & 0x20 != 0 && self.regs.dma_enabled() {
                self.start_dma();
            }
        } else if value & 0xC000 == 0x8000 {
            let reg = usize::from((value >> 8) & 0x1F);
            if let Some(slot) = self.regs.0.get_mut(reg) {
                *slot = value as u8;
            }
            self.refresh_hv_latch();
        } else {
            self.pending = true;
            self.code = (self.code & 0x3C) | (value >> 14) as u8;
            self.addr = (self.addr & 0xC000) | (value & 0x3FFF);
        }
    }

    /// Writes a word to the data port.
    pub fn write_data(&mut self, value: u16) {
        self.pending = false;
        self.write_target(value);
        if self.fill_pending {
            self.fill_pending = false;
            self.run_fill(value);
        }
    }

    /// Writes a word to the memory selected by the access code and advances.
    pub(crate) fn write_target(&mut self, value: u16) {
        match self.code & 0x0F {
            1 => self.mem.write_vram_word(self.addr, value),
            3 => self.mem.write_cram(self.addr, value),
            5 => self.mem.write_vsram(self.addr, value),
            _ => {}
        }
        self.advance();
    }

    pub(crate) fn advance(&mut self) {
        self.addr = self
            .addr
            .wrapping_add(u16::from(self.regs.auto_increment()));
    }

    /// Reads a word from the data port.
    pub fn read_data(&mut self) -> u16 {
        self.pending = false;
        let value = match self.code & 0x0F {
            0 => self.mem.read_vram_word(self.addr),
            8 => self.mem.read_cram(self.addr),
            4 => self.mem.read_vsram(self.addr),
            _ => 0,
        };
        self.advance();
        value
    }
}
