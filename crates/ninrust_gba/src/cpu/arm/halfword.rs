//! LDRH / STRH / LDRSB / LDRSH.

use super::super::{Access, Cpu, CpuBus, StepResult};

impl Cpu {
    pub(super) fn arm_halfword<B: CpuBus>(&mut self, bus: &mut B, op: u32) -> StepResult {
        let pre = op & (1 << 24) != 0;
        let up = op & (1 << 23) != 0;
        let imm = op & (1 << 22) != 0;
        let wb = op & (1 << 21) != 0;
        let load = op & (1 << 20) != 0;
        let sh = (op >> 5) & 3;
        if !load && sh != 1 {
            return self.undefined();
        }
        let rn = ((op >> 16) & 0xF) as usize;
        let rd = ((op >> 12) & 0xF) as usize;
        let offset = if imm {
            ((op >> 4) & 0xF0) | (op & 0xF)
        } else {
            self.regs[(op & 0xF) as usize]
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
            let v = match sh {
                1 => {
                    let h = u32::from(bus.read16(addr & !1, Access::NonSeq));
                    if addr & 1 != 0 { h.rotate_right(8) } else { h }
                }
                2 => i32::from(bus.read8(addr, Access::NonSeq) as i8) as u32,
                _ => {
                    if addr & 1 != 0 {
                        i32::from(bus.read8(addr, Access::NonSeq) as i8) as u32
                    } else {
                        i32::from(bus.read16(addr, Access::NonSeq) as i16) as u32
                    }
                }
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
            bus.write16(addr, v as u16, Access::NonSeq);
            if writeback {
                self.regs[rn] = moved;
            }
        }
        self.next_fetch = Access::NonSeq;
        StepResult::Normal
    }
}
