//! 68000 memory map.

use super::Bus;
use crate::m68k::bus::M68kBus;

impl Bus {
    /// True when the 68000 may access the Z80 address window ($A00000-$A0FFFF).
    ///
    /// The window is usable while the Z80 owns neither bus nor needs it: either the
    /// bus was requested, or the Z80 is held in reset (games upload the Z80 program
    /// while it is held in reset, so access must keep working in that state).
    fn z80_window_open(&self) -> bool {
        self.busreq || self.reset_held
    }

    /// Value of the BUSACK bit as read at $A11100 (bit 0): 0 means "bus granted".
    ///
    /// Hardware behaviour (Genesis Plus GX `ctrl_io_read_byte` / `zstate`, and the
    /// Plutiedev Z80 notes): the Z80 only acknowledges a bus request while it is out
    /// of reset, so bit 0 reads 0 only when BUSREQ is set AND RESET is released; in
    /// every other combination (running, or held in reset) it reads 1. Games that
    /// release the bus while the Z80 is in reset poll for bit 0 = 1 (Out Runners at
    /// $52E), which would hang if reset also reported "granted". The other bits of
    /// the register come from open bus and read as 0 here (decision R13).
    fn busack_bit(&self) -> u8 {
        u8::from(!(self.busreq && !self.reset_held))
    }

    /// Z80 address space below the bank window (shared by both CPUs).
    pub(crate) fn z80_local_read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.z80_ram[usize::from(addr & 0x1FFF)],
            0x4000..=0x5FFF => self.ym2612.read_status(),
            0x7F00..=0x7FFF => self.vdp_read8(u32::from(addr & 0x1F)),
            _ => 0xFF,
        }
    }

    /// Writes the Z80 address space below the bank window.
    pub(crate) fn z80_local_write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x3FFF => self.z80_ram[usize::from(addr & 0x1FFF)] = value,
            0x4000..=0x5FFF => self.ym2612.write((addr & 3) as u8, value),
            0x6000..=0x60FF => {
                // Nine-bit serial bank register, bit 0 shifted in from the top.
                self.bank = (self.bank >> 1) | (u32::from(value & 1) << 8);
            }
            0x7F00..=0x7FFF => self.vdp_write8(u32::from(addr & 0x1F), value),
            _ => {}
        }
    }

    pub(crate) fn vdp_read16(&mut self, off: u32) -> u16 {
        match off & 0x1E {
            0x00 | 0x02 => self.vdp.read_data(),
            0x04 | 0x06 => self.vdp.read_status(self.mclk_in_line),
            0x08..=0x0E => self.vdp.read_hv(self.mclk_in_line),
            _ => 0,
        }
    }

    pub(crate) fn vdp_read8(&mut self, off: u32) -> u8 {
        let w = self.vdp_read16(off & !1);
        if off & 1 == 0 {
            (w >> 8) as u8
        } else {
            w as u8
        }
    }

    pub(crate) fn vdp_write16(&mut self, off: u32, value: u16) {
        match off & 0x1E {
            0x00 | 0x02 => self.vdp.write_data(value),
            0x04 | 0x06 => {
                self.vdp.write_control(value);
                self.run_dma();
            }
            0x10..=0x16 => self.psg.write(value as u8),
            _ => {}
        }
    }

    pub(crate) fn vdp_write8(&mut self, off: u32, value: u8) {
        let off = off & 0x1F;
        if (0x11..=0x17).contains(&off) && off & 1 == 1 {
            self.psg.write(value);
        } else {
            self.vdp_write16(off & !1, u16::from(value) << 8 | u16::from(value));
        }
    }

    /// Performs a pending 68000 to VDP DMA and records the halt time.
    fn run_dma(&mut self) {
        let Some(req) = self.vdp.take_dma_request() else {
            return;
        };
        let base = req.source & 0xFF_FFFE & !0x1_FFFF;
        let mut offset = req.source & 0x1_FFFE;
        for _ in 0..req.words {
            let word = self.read16(base | offset);
            self.vdp.dma_write_word(word);
            offset = offset.wrapping_add(2) & 0x1_FFFF;
        }
        self.stall = self
            .stall
            .saturating_add(self.vdp.dma_stall_cycles(req.words));
    }

    fn busreq_write(&mut self, value: bool) {
        self.busreq = value;
    }

    fn reset_write(&mut self, run: bool) {
        if !run && !self.reset_held {
            self.reset_pending = true;
            self.ym2612.reset();
        }
        self.reset_held = !run;
    }
}

impl M68kBus for Bus {
    fn read8(&mut self, addr: u32) -> u8 {
        let a = addr & 0xFF_FFFF;
        match a {
            0x00_0000..=0x3F_FFFF => self.cart.read8(a),
            0xA0_0000..=0xA0_FFFF if self.z80_window_open() && a & 0xFFFF < 0x8000 => {
                self.z80_local_read((a & 0xFFFF) as u16)
            }
            0xA1_0000..=0xA1_001F => self.io.read(a & 0x1F),
            0xA1_1100 => self.busack_bit(),
            0xC0_0000..=0xDF_FFFF => self.vdp_read8(a & 0x1F),
            0xE0_0000..=0xFF_FFFF => self.work_ram[(a & 0xFFFF) as usize],
            _ => 0,
        }
    }

    fn read16(&mut self, addr: u32) -> u16 {
        let a = addr & 0xFF_FFFE;
        match a {
            0x00_0000..=0x3F_FFFF => self.cart.read16(a),
            0xA0_0000..=0xA0_FFFF => {
                let b = u16::from(self.read8(a));
                b << 8 | b
            }
            0xA1_0000..=0xA1_001F => u16::from(self.io.read(a | 1)),
            0xA1_1100 => u16::from(self.busack_bit()) << 8,
            0xC0_0000..=0xDF_FFFF => self.vdp_read16(a & 0x1F),
            0xE0_0000..=0xFF_FFFF => {
                let i = (a & 0xFFFF) as usize;
                u16::from(self.work_ram[i]) << 8 | u16::from(self.work_ram[i + 1])
            }
            _ => 0,
        }
    }

    fn write8(&mut self, addr: u32, value: u8) {
        let a = addr & 0xFF_FFFF;
        match a {
            0xA1_30F1 => self.cart.write_sram_control(value),
            0xA1_30F3..=0xA1_30FF => self.cart.write_mapper_register(a, value),
            0x00_0000..=0x3F_FFFF => self.cart.write8(a, value),
            0xA0_0000..=0xA0_FFFF if self.z80_window_open() && a & 0xFFFF < 0x8000 => {
                self.z80_local_write((a & 0xFFFF) as u16, value)
            }
            0xA1_0000..=0xA1_001F => self.io.write(a & 0x1F, value),
            0xA1_1100 => self.busreq_write(value & 1 != 0),
            0xA1_1200 => self.reset_write(value & 1 != 0),
            0xC0_0000..=0xDF_FFFF => self.vdp_write8(a & 0x1F, value),
            0xE0_0000..=0xFF_FFFF => self.work_ram[(a & 0xFFFF) as usize] = value,
            _ => {}
        }
    }

    fn write16(&mut self, addr: u32, value: u16) {
        let a = addr & 0xFF_FFFE;
        match a {
            0x00_0000..=0x3F_FFFF => self.cart.write16(a, value),
            0xA0_0000..=0xA0_FFFF => self.write8(a, (value >> 8) as u8),
            0xA1_0000..=0xA1_001F => self.io.write(a | 1, value as u8),
            0xA1_30F0 => self.cart.write_sram_control(value as u8),
            0xA1_30F2..=0xA1_30FE => self.cart.write_mapper_register(a | 1, value as u8),
            0xA1_1100 => self.busreq_write(value & 0x100 != 0),
            0xA1_1200 => self.reset_write(value & 0x100 != 0),
            0xC0_0000..=0xDF_FFFF => self.vdp_write16(a & 0x1F, value),
            0xE0_0000..=0xFF_FFFF => {
                let i = (a & 0xFFFF) as usize;
                self.work_ram[i] = (value >> 8) as u8;
                self.work_ram[i + 1] = value as u8;
            }
            _ => {}
        }
    }

    fn interrupt_level(&self) -> u8 {
        self.vdp.interrupt_level()
    }

    fn acknowledge_interrupt(&mut self, level: u8) {
        self.vdp.int_ack(level);
    }
}
