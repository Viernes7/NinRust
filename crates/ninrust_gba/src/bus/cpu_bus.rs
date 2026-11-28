//! `CpuBus` implementation: timed accesses.

use super::Bus;
use crate::cpu::{Access, CpuBus};

impl CpuBus for Bus {
    fn read8(&mut self, addr: u32, access: Access) -> u8 {
        self.pending += self.cost(addr, false, access);
        self.rd8(addr)
    }

    fn read16(&mut self, addr: u32, access: Access) -> u16 {
        self.pending += self.cost(addr, false, access);
        self.rd16(addr)
    }

    fn read32(&mut self, addr: u32, access: Access) -> u32 {
        self.pending += self.cost(addr, true, access);
        self.rd32(addr)
    }

    fn write8(&mut self, addr: u32, value: u8, access: Access) {
        self.pending += self.cost(addr, false, access);
        self.wr8(addr, value);
    }

    fn write16(&mut self, addr: u32, value: u16, access: Access) {
        self.pending += self.cost(addr, false, access);
        self.wr16(addr, value);
    }

    fn write32(&mut self, addr: u32, value: u32, access: Access) {
        self.pending += self.cost(addr, true, access);
        self.wr32(addr, value);
    }

    fn idle(&mut self, cycles: u32) {
        self.pending += cycles;
    }

    fn irq_pending(&self) -> bool {
        self.irq.pending()
    }

    fn code_fetching(&mut self, addr: u32) {
        self.last_fetch_addr = addr;
    }

    fn code_fetched(&mut self, addr: u32, value: u32) {
        self.last_fetch_addr = addr;
        self.last_fetch = value;
        if addr < 0x4000 {
            self.bios_latch = value;
        }
    }
}
