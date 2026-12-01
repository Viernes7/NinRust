//! Address decoding shared by the 65C816 and the DMA controller.

use crate::apu::Apu;
use crate::cart::Cartridge;
use crate::dma::DmaBus;
use crate::io::CpuIo;
use crate::ppu::Ppu;

/// WRAM size in bytes.
pub(super) const WRAM_SIZE: usize = 0x20000;

/// Borrowed view of every device reachable through the memory map except the
/// DMA registers (handled by the bus itself) and the clock.
pub(super) struct View<'a> {
    pub cart: &'a mut Cartridge,
    pub wram: &'a mut [u8],
    pub ppu: &'a mut Ppu,
    pub apu: &'a mut Apu,
    pub io: &'a mut CpuIo,
    pub wram_addr: &'a mut u32,
    /// Open-bus value (the CPU's last byte).
    pub mdr: u8,
    /// Horizontal counter used when `$2137` latches the counters.
    pub h: u16,
    /// Current line.
    pub v: u16,
}

impl View<'_> {
    /// Reads a PPU/APU/WRAM-port register `$2100-$217F`/`$2180-$2183`.
    pub fn read_b(&mut self, reg: u8) -> u8 {
        match reg {
            0x00..=0x3F => {
                if reg == 0x37 {
                    self.ppu.latch_hv(self.h, self.v);
                }
                self.ppu.read(reg, self.mdr)
            }
            0x40..=0x7F => self.apu.cpu_read(reg & 3),
            0x80 => {
                let a = *self.wram_addr;
                *self.wram_addr = (a + 1) & 0x1FFFF;
                self.wram[a as usize]
            }
            _ => self.mdr,
        }
    }

    /// Writes a B-bus register.
    pub fn write_b(&mut self, reg: u8, value: u8) {
        match reg {
            0x00..=0x3F => self.ppu.write(reg, value),
            0x40..=0x7F => self.apu.cpu_write(reg & 3, value),
            0x80 => {
                let a = *self.wram_addr;
                *self.wram_addr = (a + 1) & 0x1FFFF;
                self.wram[a as usize] = value;
            }
            0x81 => *self.wram_addr = (*self.wram_addr & 0x1FF00) | u32::from(value),
            0x82 => *self.wram_addr = (*self.wram_addr & 0x100FF) | (u32::from(value) << 8),
            0x83 => *self.wram_addr = (*self.wram_addr & 0x0FFFF) | (u32::from(value & 1) << 16),
            _ => {}
        }
    }

    /// Reads a full 24-bit address. `a_bus` blocks `$21xx` (DMA A-bus rules).
    pub fn read(&mut self, addr: u32, a_bus: bool) -> u8 {
        let bank = (addr >> 16) as u8;
        let off = addr as u16;
        if matches!(bank, 0x7E | 0x7F) {
            return self.wram[(addr & 0x1FFFF) as usize];
        }
        if bank & 0x40 == 0 {
            match off {
                0..=0x1FFF => return self.wram[usize::from(off)],
                0x2100..=0x21FF if !a_bus => return self.read_b(off as u8),
                0x2000..=0x5FFF => {
                    return match off {
                        0x4016 | 0x4017 | 0x4210..=0x421F => self.io.read(off, self.mdr),
                        _ => self.mdr,
                    };
                }
                _ => {}
            }
        }
        self.cart.read(addr).unwrap_or(self.mdr)
    }

    /// Writes a full 24-bit address (DMA registers excluded).
    pub fn write(&mut self, addr: u32, value: u8, a_bus: bool) {
        let bank = (addr >> 16) as u8;
        let off = addr as u16;
        if matches!(bank, 0x7E | 0x7F) {
            self.wram[(addr & 0x1FFFF) as usize] = value;
            return;
        }
        if bank & 0x7F < 0x40 {
            match off {
                0..=0x1FFF => self.wram[usize::from(off)] = value,
                0x2100..=0x21FF if !a_bus => self.write_b(off as u8, value),
                0x4016 | 0x4200..=0x420D => self.io.write(off, value),
                0x2000..=0x5FFF => {}
                _ => self.cart.write(addr, value),
            }
            return;
        }
        self.cart.write(addr, value);
    }
}

impl DmaBus for View<'_> {
    fn read_a(&mut self, addr: u32) -> u8 {
        self.read(addr, true)
    }
    fn write_a(&mut self, addr: u32, value: u8) {
        self.write(addr, value, true);
    }
    fn read_b(&mut self, reg: u8) -> u8 {
        View::read_b(self, reg)
    }
    fn write_b(&mut self, reg: u8, value: u8) {
        View::write_b(self, reg, value);
    }
}
