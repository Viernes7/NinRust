//! Region decode: untimed reads and writes of 8/16/32 bits.

use super::Bus;

fn le16(m: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([m[i], m[i + 1]])
}

fn le32(m: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]])
}

fn put16(m: &mut [u8], i: usize, v: u16) {
    m[i..i + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(m: &mut [u8], i: usize, v: u32) {
    m[i..i + 4].copy_from_slice(&v.to_le_bytes());
}

impl Bus {
    /// The word a read of the BIOS area returns (protected after leaving it).
    fn bios_word(&self, addr: u32) -> u32 {
        if self.last_fetch_addr < 0x4000 {
            le32(&self.bios[..], (addr & 0x3FFC) as usize)
        } else {
            self.bios_latch
        }
    }

    /// Reads a byte without timing.
    pub(crate) fn rd8(&mut self, addr: u32) -> u8 {
        match addr >> 24 {
            0x00 if addr < 0x4000 => (self.bios_word(addr) >> ((addr & 3) * 8)) as u8,
            0x02 => self.ewram[(addr & 0x3_FFFF) as usize],
            0x03 => self.iwram[(addr & 0x7FFF) as usize],
            0x04 => self.io_read8(addr),
            0x05 => self.ppu.pal_read8(addr),
            0x06 => self.ppu.vram_read8(addr),
            0x07 => self.ppu.oam_read8(addr),
            0x0D if self.cart.is_eeprom_addr(addr) => {
                (self.cart.eeprom_read16(addr) >> ((addr & 1) * 8)) as u8
            }
            0x08..=0x0D => self.cart.read_rom8(addr),
            0x0E | 0x0F => self.cart.save_read8(addr),
            _ => (self.last_fetch >> ((addr & 3) * 8)) as u8,
        }
    }

    /// Reads a halfword (address aligned down) without timing.
    pub(crate) fn rd16(&mut self, addr: u32) -> u16 {
        let addr = addr & !1;
        match addr >> 24 {
            0x00 if addr < 0x4000 => (self.bios_word(addr) >> ((addr & 2) * 8)) as u16,
            0x02 => le16(&self.ewram, (addr & 0x3_FFFE) as usize),
            0x03 => le16(&self.iwram, (addr & 0x7FFE) as usize),
            0x04 => self.io_read16(addr),
            0x05 => self.ppu.pal_read16(addr),
            0x06 => self.ppu.vram_read16(addr),
            0x07 => self.ppu.oam_read16(addr),
            0x0D if self.cart.is_eeprom_addr(addr) => self.cart.eeprom_read16(addr),
            0x08..=0x0D => self.cart.read_rom16(addr),
            0x0E | 0x0F => u16::from(self.cart.save_read8(addr)) * 0x0101,
            _ => (self.last_fetch >> ((addr & 2) * 8)) as u16,
        }
    }

    /// Reads a word (address aligned down) without timing.
    pub(crate) fn rd32(&mut self, addr: u32) -> u32 {
        let addr = addr & !3;
        match addr >> 24 {
            0x00 if addr < 0x4000 => self.bios_word(addr),
            0x02 => le32(&self.ewram, (addr & 0x3_FFFC) as usize),
            0x03 => le32(&self.iwram, (addr & 0x7FFC) as usize),
            0x04 => self.io_read32(addr),
            0x05 => self.ppu.pal_read32(addr),
            0x06 => self.ppu.vram_read32(addr),
            0x07 => self.ppu.oam_read32(addr),
            0x0D if self.cart.is_eeprom_addr(addr) => {
                let lo = u32::from(self.cart.eeprom_read16(addr));
                lo | u32::from(self.cart.eeprom_read16(addr + 2)) << 16
            }
            0x08..=0x0D => self.cart.read_rom32(addr),
            0x0E | 0x0F => u32::from(self.cart.save_read8(addr)) * 0x0101_0101,
            _ => self.last_fetch,
        }
    }

    /// Writes a byte without timing.
    pub(crate) fn wr8(&mut self, addr: u32, v: u8) {
        match addr >> 24 {
            0x02 => self.ewram[(addr & 0x3_FFFF) as usize] = v,
            0x03 => self.iwram[(addr & 0x7FFF) as usize] = v,
            0x04 => self.io_write8(addr, v),
            0x05 => self.ppu.pal_write8(addr, v),
            0x06 => self.ppu.vram_write8(addr, v),
            0x07 => self.ppu.oam_write8(addr, v),
            0x0D if self.cart.is_eeprom_addr(addr) => self.cart.eeprom_write16(addr, u16::from(v)),
            0x0E | 0x0F => self.cart.save_write8(addr, v),
            _ => {}
        }
    }

    /// Writes a halfword without timing (the unaligned address picks the SRAM lane).
    pub(crate) fn wr16(&mut self, raw: u32, v: u16) {
        let addr = raw & !1;
        match addr >> 24 {
            0x02 => put16(&mut self.ewram, (addr & 0x3_FFFE) as usize, v),
            0x03 => put16(&mut self.iwram, (addr & 0x7FFE) as usize, v),
            0x04 => self.io_write16(addr, v),
            0x05 => self.ppu.pal_write16(addr, v),
            0x06 => self.ppu.vram_write16(addr, v),
            0x07 => self.ppu.oam_write16(addr, v),
            0x0D if self.cart.is_eeprom_addr(addr) => self.cart.eeprom_write16(addr, v),
            0x0E | 0x0F => self.cart.save_write8(raw, (v >> ((raw & 1) * 8)) as u8),
            _ => {}
        }
    }

    /// Writes a word without timing (the unaligned address picks the SRAM lane).
    pub(crate) fn wr32(&mut self, raw: u32, v: u32) {
        let addr = raw & !3;
        match addr >> 24 {
            0x02 => put32(&mut self.ewram, (addr & 0x3_FFFC) as usize, v),
            0x03 => put32(&mut self.iwram, (addr & 0x7FFC) as usize, v),
            0x04 => self.io_write32(addr, v),
            0x05 => self.ppu.pal_write32(addr, v),
            0x06 => self.ppu.vram_write32(addr, v),
            0x07 => self.ppu.oam_write32(addr, v),
            0x0D if self.cart.is_eeprom_addr(addr) => self.cart.eeprom_write16(addr, v as u16),
            0x0E | 0x0F => self.cart.save_write8(raw, (v >> ((raw & 3) * 8)) as u8),
            _ => {}
        }
    }
}
