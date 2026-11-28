//! `DmaBus` implementation: same decode and wait states as the CPU.

use super::Bus;
use crate::cpu::Access;
use crate::dma::DmaBus;

impl DmaBus for Bus {
    fn dma_read16(&mut self, addr: u32, access: Access) -> u16 {
        self.pending += self.cost(addr, false, access);
        self.rd16(addr)
    }

    fn dma_read32(&mut self, addr: u32, access: Access) -> u32 {
        self.pending += self.cost(addr, true, access);
        self.rd32(addr)
    }

    fn dma_write16(&mut self, addr: u32, value: u16, access: Access) {
        self.pending += self.cost(addr, false, access);
        self.wr16(addr, value);
    }

    fn dma_write32(&mut self, addr: u32, value: u32, access: Access) {
        self.pending += self.cost(addr, true, access);
        self.wr32(addr, value);
    }

    fn dma_start(&mut self, channel: usize, src: u32, dst: u32, count: u32) {
        if channel == 3 && (self.cart.is_eeprom_addr(src) || self.cart.is_eeprom_addr(dst)) {
            self.cart.eeprom_transfer_len(count);
        }
        self.pending += 2;
    }
}
