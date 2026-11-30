//! Z80 memory map, seen through a borrowed [`Bus`].

use super::Bus;
use crate::m68k::bus::M68kBus;
use crate::z80::Z80Bus;

/// Z80 side of the bus.
pub struct Z80View<'a>(pub &'a mut Bus);

impl Z80View<'_> {
    fn window_addr(&self, addr: u16) -> u32 {
        (self.0.bank << 15 | u32::from(addr & 0x7FFF)) & 0xFF_FFFF
    }
}

impl Z80Bus for Z80View<'_> {
    fn read(&mut self, addr: u16) -> u8 {
        if addr < 0x8000 {
            return self.0.z80_local_read(addr);
        }
        let a = self.window_addr(addr);
        if (0xA0_0000..0xA1_0000).contains(&a) {
            return 0xFF;
        }
        self.0.read8(a)
    }

    fn write(&mut self, addr: u16, value: u8) {
        if addr < 0x8000 {
            self.0.z80_local_write(addr, value);
            return;
        }
        let a = self.window_addr(addr);
        if !(0xA0_0000..0xA1_0000).contains(&a) {
            self.0.write8(a, value);
        }
    }

    fn port_in(&mut self, _port: u16) -> u8 {
        0xFF
    }

    fn port_out(&mut self, _port: u16, _value: u8) {}

    fn int_line(&self) -> bool {
        self.0.z80_int
    }
}
