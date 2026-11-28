//! Execution of a DMA burst.

use super::Dma;
use super::bus::DmaBus;
use crate::cpu::bus::Access;
use crate::irq::IRQ_DMA0;

impl Dma {
    /// Runs the highest-priority pending channel to completion and returns the
    /// IRQ_DMAx bits raised (0 if nothing ran).
    ///
    /// Reads from addresses below 0x02000000 (BIOS) never reach the bus: they
    /// return the value of the last read of this controller (open-bus latch).
    pub fn run(&mut self, bus: &mut impl DmaBus) -> u16 {
        let Some(idx) = self.channels.iter().position(|c| c.pending) else {
            return 0;
        };
        let ch = &mut self.channels[idx];
        let fifo = ch.timing() == 3 && (idx == 1 || idx == 2);
        let word = ch.word() || fifo;
        let unit: u32 = if word { 4 } else { 2 };
        let count = if fifo { 4 } else { ch.remaining };
        let mut src = ch.src & !(unit - 1);
        let mut dst = ch.dst & !(unit - 1);
        let dst_ctrl = if fifo { 2 } else { ch.dst_ctrl() };
        let src_ctrl = ch.src_ctrl();
        bus.dma_start(idx, src, dst, count);
        for i in 0..count {
            let access = if i == 0 { Access::NonSeq } else { Access::Seq };
            if src >= 0x0200_0000 {
                self.latch = if word {
                    bus.dma_read32(src, access)
                } else {
                    let v = u32::from(bus.dma_read16(src, access));
                    v | (v << 16)
                };
            }
            if word {
                bus.dma_write32(dst, self.latch, access);
            } else {
                let half = (self.latch >> ((dst & 2) * 8)) as u16;
                bus.dma_write16(dst, half, access);
            }
            src = step(src, src_ctrl, unit);
            dst = step(dst, dst_ctrl, unit);
        }
        let ch = &mut self.channels[idx];
        ch.src = src;
        ch.dst = dst;
        ch.pending = false;
        if ch.repeat() && ch.timing() != 0 {
            ch.remaining = ch.latch_count(idx);
            if ch.dst_ctrl() == 3 {
                ch.dst = ch.dad;
            }
        } else {
            ch.ctrl &= !0x8000;
        }
        if ch.irq_enabled() { IRQ_DMA0 << idx } else { 0 }
    }
}

/// Moves an address: 0 and 3 increment, 1 decrement, 2 fixed.
fn step(addr: u32, ctrl: u16, unit: u32) -> u32 {
    match ctrl {
        1 => addr.wrapping_sub(unit),
        2 => addr,
        _ => addr.wrapping_add(unit),
    }
}
