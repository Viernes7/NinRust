//! `HleBus` implementation: untimed accesses for the HLE BIOS.

use super::Bus;
use crate::hle_bios::HleBus;

impl HleBus for Bus {
    fn read8(&mut self, addr: u32) -> u8 {
        self.rd8(addr)
    }

    fn read16(&mut self, addr: u32) -> u16 {
        self.rd16(addr & !1)
    }

    fn read32(&mut self, addr: u32) -> u32 {
        self.rd32(addr & !3)
    }

    fn write8(&mut self, addr: u32, v: u8) {
        self.wr8(addr, v);
    }

    fn write16(&mut self, addr: u32, v: u16) {
        self.wr16(addr & !1, v);
    }

    fn write32(&mut self, addr: u32, v: u32) {
        self.wr32(addr & !3, v);
    }
}
