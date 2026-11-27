//! CPU-visible registers $2000-$2007.

use super::Ppu;
use super::bus::{FetchKind, PpuBus};

impl Ppu {
    /// Reads register `reg` (0x2000-0x2007, already mirrored).
    pub fn cpu_read<B: PpuBus>(&mut self, reg: u16, bus: &mut B) -> u8 {
        match reg & 7 {
            2 => self.read_status(),
            4 => {
                self.latch = self.read_oam_data();
                self.latch
            }
            7 => self.read_data(bus),
            _ => self.latch,
        }
    }

    /// Writes register `reg` (0x2000-0x2007, already mirrored).
    pub fn cpu_write<B: PpuBus>(&mut self, reg: u16, value: u8, bus: &mut B) {
        self.latch = value;
        match reg & 7 {
            0 => {
                self.ctrl = value;
                self.t = (self.t & !0x0C00) | (u16::from(value & 3) << 10);
            }
            1 => self.mask = value,
            3 => self.oam_addr = value,
            4 => self.write_oam_data(value),
            5 => self.write_scroll(value),
            6 => self.write_address(value, bus),
            7 => self.write_data(value, bus),
            _ => {}
        }
    }

    fn read_status(&mut self) -> u8 {
        let flags = (u8::from(self.vblank) << 7)
            | (u8::from(self.sprite0_hit) << 6)
            | (u8::from(self.overflow) << 5);
        if self.scanline == 241 && self.dot == 1 {
            // The read that lands on the PPU clock which sets the flag returns
            // "clear" and suppresses the flag (the next dot to process is 1).
            self.suppress_vblank = true;
        }
        self.vblank = false;
        self.w = false;
        self.latch = (self.latch & 0x1F) | flags;
        self.latch
    }

    fn read_oam_data(&self) -> u8 {
        if self.is_rendering_now() && self.scanline < 240 && (1..=64).contains(&self.dot) {
            return 0xFF;
        }
        let value = self.oam[usize::from(self.oam_addr)];
        if self.oam_addr & 3 == 2 {
            value & 0xE3
        } else {
            value
        }
    }

    fn write_oam_data(&mut self, value: u8) {
        if self.is_rendering_now() {
            // Writes during rendering do not store; OAMADDR glitches by 4.
            self.oam_addr = self.oam_addr.wrapping_add(4);
        } else {
            self.write_oam_dma(value);
        }
    }

    fn write_scroll(&mut self, value: u8) {
        if !self.w {
            self.t = (self.t & !0x001F) | u16::from(value >> 3);
            self.x = value & 7;
        } else {
            self.t =
                (self.t & !0x73E0) | (u16::from(value & 7) << 12) | (u16::from(value & 0xF8) << 2);
        }
        self.w = !self.w;
    }

    fn write_address<B: PpuBus>(&mut self, value: u8, bus: &mut B) {
        if !self.w {
            self.t = (self.t & 0x00FF) | (u16::from(value & 0x3F) << 8);
        } else {
            self.t = (self.t & 0x7F00) | u16::from(value);
            self.v = self.t;
            bus.set_address(self.v & 0x3FFF);
        }
        self.w = !self.w;
    }

    fn read_data<B: PpuBus>(&mut self, bus: &mut B) -> u8 {
        let addr = self.v & 0x3FFF;
        let value = if addr >= 0x3F00 {
            self.read_buffer = bus.ppu_read(addr & 0x2FFF, FetchKind::Cpu);
            (self.palette[palette_index(addr)] & 0x3F) | (self.latch & 0xC0)
        } else {
            let old = self.read_buffer;
            self.read_buffer = bus.ppu_read(addr, FetchKind::Cpu);
            old
        };
        self.latch = value;
        self.advance_vram_address(bus);
        value
    }

    fn write_data<B: PpuBus>(&mut self, value: u8, bus: &mut B) {
        let addr = self.v & 0x3FFF;
        if addr >= 0x3F00 {
            self.palette[palette_index(addr)] = value & 0x3F;
        } else {
            bus.ppu_write(addr, value);
        }
        self.advance_vram_address(bus);
    }

    /// The v increment after a $2007 access (glitchy while rendering).
    fn advance_vram_address<B: PpuBus>(&mut self, bus: &mut B) {
        if self.is_rendering_now() {
            self.increment_coarse_x();
            self.increment_y();
        } else {
            let step = if self.ctrl & 0x04 != 0 { 32 } else { 1 };
            self.v = self.v.wrapping_add(step) & 0x7FFF;
            bus.set_address(self.v & 0x3FFF);
        }
    }
}

/// Index into palette RAM for a PPU address (with the $3F10 mirrors).
pub(super) fn palette_index(addr: u16) -> usize {
    let index = usize::from(addr & 0x1F);
    if index & 0x13 == 0x10 {
        index & 0x0F
    } else {
        index
    }
}
