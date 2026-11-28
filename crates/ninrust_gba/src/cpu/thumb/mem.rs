//! Formats 6-13: loads, stores, address generation and SP adjustment.

use super::super::{Access, Cpu, CpuBus};

/// Width and signedness of a single transfer.
#[derive(Clone, Copy)]
enum Size {
    Word,
    Byte,
    Half,
    SByte,
    SHalf,
}

impl Cpu {
    /// One load or store with the ARM7TDMI misalignment rules.
    fn t_transfer<B: CpuBus>(&mut self, bus: &mut B, size: Size, load: bool, rd: usize, addr: u32) {
        if load {
            let v = match size {
                Size::Word => bus
                    .read32(addr & !3, Access::NonSeq)
                    .rotate_right(8 * (addr & 3)),
                Size::Byte => u32::from(bus.read8(addr, Access::NonSeq)),
                Size::Half => {
                    let h = u32::from(bus.read16(addr & !1, Access::NonSeq));
                    if addr & 1 != 0 { h.rotate_right(8) } else { h }
                }
                Size::SByte => i32::from(bus.read8(addr, Access::NonSeq) as i8) as u32,
                Size::SHalf => {
                    if addr & 1 != 0 {
                        i32::from(bus.read8(addr, Access::NonSeq) as i8) as u32
                    } else {
                        i32::from(bus.read16(addr, Access::NonSeq) as i16) as u32
                    }
                }
            };
            bus.idle(1);
            self.regs[rd] = v;
        } else {
            let v = self.regs[rd];
            match size {
                Size::Word => bus.write32(addr, v, Access::NonSeq),
                Size::Byte | Size::SByte => bus.write8(addr, v as u8, Access::NonSeq),
                Size::Half | Size::SHalf => bus.write16(addr, v as u16, Access::NonSeq),
            }
        }
        self.next_fetch = Access::NonSeq;
    }

    /// Format 6: LDR Rd,[PC,#imm].
    pub(super) fn t_pc_load<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let addr = (self.regs[15] & !2).wrapping_add((op & 0xFF) * 4);
        self.t_transfer(bus, Size::Word, true, ((op >> 8) & 7) as usize, addr);
    }

    /// Formats 7 and 8: load/store with register offset.
    pub(super) fn t_ldst_reg<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let addr =
            self.regs[((op >> 3) & 7) as usize].wrapping_add(self.regs[((op >> 6) & 7) as usize]);
        let rd = (op & 7) as usize;
        let (size, load) = if op & 0x200 == 0 {
            let size = if op & 0x400 != 0 {
                Size::Byte
            } else {
                Size::Word
            };
            (size, op & 0x800 != 0)
        } else {
            match (op >> 10) & 3 {
                0 => (Size::Half, false),
                1 => (Size::SByte, true),
                2 => (Size::Half, true),
                _ => (Size::SHalf, true),
            }
        };
        self.t_transfer(bus, size, load, rd, addr);
    }

    /// Format 9: load/store with 5-bit immediate offset.
    pub(super) fn t_ldst_imm<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let off = (op >> 6) & 0x1F;
        let (size, off) = if op & 0x1000 != 0 {
            (Size::Byte, off)
        } else {
            (Size::Word, off * 4)
        };
        let addr = self.regs[((op >> 3) & 7) as usize].wrapping_add(off);
        self.t_transfer(bus, size, op & 0x800 != 0, (op & 7) as usize, addr);
    }

    /// Format 10: LDRH/STRH with immediate offset.
    pub(super) fn t_ldst_half<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let addr = self.regs[((op >> 3) & 7) as usize].wrapping_add(((op >> 6) & 0x1F) * 2);
        self.t_transfer(bus, Size::Half, op & 0x800 != 0, (op & 7) as usize, addr);
    }

    /// Format 11: SP-relative load/store.
    pub(super) fn t_ldst_sp<B: CpuBus>(&mut self, bus: &mut B, op: u32) {
        let addr = self.regs[13].wrapping_add((op & 0xFF) * 4);
        self.t_transfer(
            bus,
            Size::Word,
            op & 0x800 != 0,
            ((op >> 8) & 7) as usize,
            addr,
        );
    }

    /// Format 12: ADD Rd,PC/SP,#imm.
    pub(super) fn t_load_addr(&mut self, op: u32) {
        let base = if op & 0x800 != 0 {
            self.regs[13]
        } else {
            self.regs[15] & !2
        };
        self.regs[((op >> 8) & 7) as usize] = base.wrapping_add((op & 0xFF) * 4);
    }

    /// Format 13: ADD SP,#+/-imm.
    pub(super) fn t_add_sp(&mut self, op: u32) {
        let off = (op & 0x7F) * 4;
        self.regs[13] = if op & 0x80 != 0 {
            self.regs[13].wrapping_sub(off)
        } else {
            self.regs[13].wrapping_add(off)
        };
    }
}
