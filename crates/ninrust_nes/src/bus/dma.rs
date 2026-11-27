//! OAM and DMC DMA.

use super::Bus;

impl Bus {
    /// OAM DMA from page `page`: halt (+ alignment on an even write cycle) then
    /// 256 read/write pairs.
    ///
    /// The CPU polled interrupts for the `STA $4014` before the DMA stalled it,
    /// so the lines the CPU sees afterwards are those from before the DMA; the
    /// interrupts that arrive during it are polled by the next instruction.
    pub(super) fn oam_dma(&mut self, page: u8) {
        let polled = self.prev;
        self.tick();
        if self.cycles & 1 == 0 {
            self.tick();
        }
        let base = u16::from(page) << 8;
        for i in 0..256u16 {
            let byte = self.read_cycle(base | i);
            self.ppu.write_oam_dma(byte);
            self.tick();
        }
        self.prev = polled;
    }

    /// Stalls the CPU for a pending DMC sample fetch (4-cycle approximation).
    pub(super) fn service_dmc_dma(&mut self) {
        if let Some(addr) = self.apu.dmc_dma_request() {
            for _ in 0..3 {
                self.tick();
            }
            let byte = self.read_cycle(addr);
            self.apu.dmc_dma_complete(byte);
        }
    }
}
