//! LDR / STR / LDRB / STRB.

use super::super::shifter::shift_imm;
use super::super::{Access, Cpu, CpuBus};

impl Cpu {
    pub(super) fn arm_single_transfer<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let pre = op & (1 << 24) != 0;
        let up = op & (1 << 23) != 0;
        let byte = op & (1 << 22) != 0;
        let wb = op & (1 << 21) != 0;
        let load = op & (1 << 20) != 0;
        let rn = ((op >> 16) & 0xF) as usize;
        let rd = ((op >> 12) & 0xF) as usize;
        let offset = if op & (1 << 25) != 0 {
            let c = self.flag_c();
            shift_imm(
                (op >> 5) & 3,
                self.regs[(op & 0xF) as usize],
                (op >> 7) & 0x1F,
                c,
            )
            .0
        } else {
            op & 0xFFF
        };
        let base = self.regs[rn];
        let moved = if up {
            base.wrapping_add(offset)
        } else {
            base.wrapping_sub(offset)
        };
        let addr = if pre { moved } else { base };
        let writeback = !pre || wb;
        if load {
            let v = if byte {
                u32::from(bus.read8(addr, Access::NonSeq))
            } else {
                bus.read32(addr & !3, Access::NonSeq)
                    .rotate_right(8 * (addr & 3))
            };
            bus.idle(1);
            if writeback {
                self.regs[rn] = moved;
            }
            if rd == 15 {
                self.write_pc(v);
            } else {
                self.regs[rd] = v;
            }
        } else {
            let mut v = self.regs[rd];
            if rd == 15 {
                v = v.wrapping_add(4);
            }
            if byte {
                bus.write8(addr, v as u8, Access::NonSeq);
            } else {
                bus.write32(addr, v, Access::NonSeq);
            }
            if writeback {
                self.regs[rn] = moved;
            }
        }
        self.next_fetch = Access::NonSeq;
    }
}
