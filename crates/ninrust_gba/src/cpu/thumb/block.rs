//! Formats 14-15: PUSH/POP and LDMIA/STMIA.

use super::super::{Access, Cpu, CpuBus};

impl Cpu {
    /// Transfer the registers of `list` (bit 15 = r15) from ascending addresses
    /// starting at `start`. `stm_base` is `(rb, written_back_value)` for STMIA.
    /// Returns the loaded r15 value, if any.
    fn t_block_xfer<B: CpuBus>(
        &mut self,
        bus: &mut B,
        load: bool,
        start: u32,
        list: u32,
        stm_base: Option<(usize, u32)>,
    ) -> Option<u32> {
        let first = list.trailing_zeros() as usize;
        let mut addr = start;
        let mut access = Access::NonSeq;
        let mut new_pc = None;
        for i in 0..16usize {
            if list >> i & 1 == 0 {
                continue;
            }
            if load {
                let v = bus.read32(addr & !3, access);
                if i == 15 {
                    new_pc = Some(v);
                } else {
                    self.regs[i] = v;
                }
            } else {
                let v = match stm_base {
                    _ if i == 15 => self.regs[15].wrapping_add(2),
                    Some((rb, end)) if i == rb && i != first => end,
                    _ => self.regs[i],
                };
                bus.write32(addr & !3, v, access);
            }
            addr = addr.wrapping_add(4);
            access = Access::Seq;
        }
        if load {
            bus.idle(1);
        }
        self.next_fetch = Access::NonSeq;
        new_pc
    }

    /// Format 14: PUSH {rlist[,LR]}.
    pub(super) fn t_push<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let mut list = op & 0xFF;
        if op & 0x100 != 0 {
            list |= 1 << 14;
        }
        let empty = list == 0;
        if empty {
            list = 0x8000;
        }
        let n = if empty { 16 } else { list.count_ones() };
        let low = self.regs[13].wrapping_sub(4 * n);
        self.t_block_xfer(bus, false, low, list, None);
        self.regs[13] = low;
    }

    /// Format 14: POP {rlist[,PC]}.
    pub(super) fn t_pop<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let mut list = op & 0xFF;
        if op & 0x100 != 0 {
            list |= 1 << 15;
        }
        let empty = list == 0;
        if empty {
            list = 0x8000;
        }
        let n = if empty { 16 } else { list.count_ones() };
        let sp = self.regs[13];
        let pc = self.t_block_xfer(bus, true, sp, list, None);
        self.regs[13] = sp.wrapping_add(4 * n);
        if let Some(v) = pc {
            self.write_pc(v);
        }
    }

    /// Format 15: LDMIA/STMIA Rb!,{rlist}.
    pub(super) fn t_block<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let rb = ((op >> 8) & 7) as usize;
        let load = op & 0x800 != 0;
        let mut list = op & 0xFF;
        let empty = list == 0;
        if empty {
            list = 0x8000;
        }
        let n = if empty { 16 } else { list.count_ones() };
        let base = self.regs[rb];
        let end = base.wrapping_add(4 * n);
        let pc = self.t_block_xfer(bus, load, base, list, Some((rb, end)));
        if !(load && list >> rb & 1 != 0) {
            self.regs[rb] = end;
        }
        if let Some(v) = pc {
            self.write_pc(v);
        }
    }
}
