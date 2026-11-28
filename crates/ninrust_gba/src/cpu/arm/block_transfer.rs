//! LDM / STM.

use super::super::{Access, Cpu, CpuBus};

impl Cpu {
    pub(super) fn arm_block<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let pre = op & (1 << 24) != 0;
        let up = op & (1 << 23) != 0;
        let s = op & (1 << 22) != 0;
        let wb = op & (1 << 21) != 0;
        let load = op & (1 << 20) != 0;
        let rn = ((op >> 16) & 0xF) as usize;
        let mut list = op & 0xFFFF;
        let empty = list == 0;
        if empty {
            list = 0x8000;
        }
        let n = if empty { 16 } else { list.count_ones() };
        let base = self.regs[rn];
        let (start, end_base) = if up {
            (
                base.wrapping_add(if pre { 4 } else { 0 }),
                base.wrapping_add(4 * n),
            )
        } else {
            let low = base.wrapping_sub(4 * n);
            (low.wrapping_add(if pre { 0 } else { 4 }), low)
        };
        let user_bank = s && !(load && list & 0x8000 != 0);
        let first_reg = list.trailing_zeros() as usize;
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
                } else if user_bank {
                    self.set_user_reg(i, v);
                } else {
                    self.regs[i] = v;
                }
            } else {
                let v = if i == 15 {
                    self.regs[15].wrapping_add(4)
                } else if i == rn && i != first_reg && wb {
                    end_base
                } else if user_bank {
                    self.user_reg(i)
                } else {
                    self.regs[i]
                };
                bus.write32(addr & !3, v, access);
            }
            addr = addr.wrapping_add(4);
            access = Access::Seq;
        }
        if wb && !(load && list >> rn & 1 != 0) {
            self.regs[rn] = end_base;
        }
        if load {
            bus.idle(1);
            if let Some(v) = new_pc {
                if s {
                    self.restore_spsr();
                }
                self.write_pc(v);
            }
        }
        self.next_fetch = Access::NonSeq;
    }
}
