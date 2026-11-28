//! SWP / SWPB.

use super::super::{Access, Cpu, CpuBus};

impl Cpu {
    pub(super) fn arm_swap<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let rn = ((op >> 16) & 0xF) as usize;
        let rd = ((op >> 12) & 0xF) as usize;
        let src = self.regs[(op & 0xF) as usize];
        let addr = self.regs[rn];
        let loaded = if op & (1 << 22) != 0 {
            let v = u32::from(bus.read8(addr, Access::NonSeq));
            bus.write8(addr, src as u8, Access::NonSeq);
            v
        } else {
            let v = bus
                .read32(addr & !3, Access::NonSeq)
                .rotate_right(8 * (addr & 3));
            bus.write32(addr & !3, src, Access::NonSeq);
            v
        };
        bus.idle(1);
        self.next_fetch = Access::NonSeq;
        self.regs[rd] = loaded;
    }
}
