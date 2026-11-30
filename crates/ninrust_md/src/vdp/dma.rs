//! DMA engines: 68000 to VDP (driven by the bus), VRAM fill and VRAM copy.

use super::Vdp;

/// A pending 68000 to VDP transfer for the bus to perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaRequest {
    /// First 68000 byte address to read.
    pub source: u32,
    /// Number of words to transfer.
    pub words: u32,
}

const CYCLES_PER_LINE_68K_NUM: u32 = 3420;
const CYCLES_PER_LINE_68K_DEN: u32 = 7;

impl Vdp {
    /// Starts the DMA selected by register 23 after a control command.
    pub(crate) fn start_dma(&mut self) {
        match self.regs.dma_mode() {
            0 | 1 => {
                let words = self.regs.dma_length();
                let source = self.regs.dma_source_68k();
                self.dma_request = Some(DmaRequest { source, words });
                self.dma_remaining = words.saturating_mul(2);
                self.dma_kind = 0;
                // Source low bits advance and the length counts down to zero.
                let next = (source >> 1).wrapping_add(words);
                self.regs.0[21] = next as u8;
                self.regs.0[22] = (next >> 8) as u8;
                self.regs.0[19] = 0;
                self.regs.0[20] = 0;
            }
            2 => self.fill_pending = true,
            _ => self.run_copy(),
        }
    }

    /// Takes the pending 68000 to VDP request, if any.
    pub fn take_dma_request(&mut self) -> Option<DmaRequest> {
        self.dma_request.take()
    }

    /// Receives one word of a 68000 to VDP transfer.
    pub fn dma_write_word(&mut self, value: u16) {
        self.write_target(value);
    }

    /// 68000 cycles the CPU is halted for a transfer of `words` words.
    pub fn dma_stall_cycles(&self, words: u32) -> u32 {
        let rate = self.dma_rate(0).max(1);
        let lines = words.saturating_mul(2).div_ceil(rate);
        lines.saturating_mul(CYCLES_PER_LINE_68K_NUM) / CYCLES_PER_LINE_68K_DEN
    }

    /// Bytes per line for a DMA kind (0 = 68000, 1 = fill, 2 = copy).
    pub(crate) fn dma_rate(&self, kind: u8) -> u32 {
        let h40 = self.regs.h40();
        let blank = self.blanking();
        match (kind, blank, h40) {
            (0, false, true) => 18,
            (0, false, false) => 16,
            (0, true, true) => 205,
            (0, true, false) => 167,
            (1, false, true) => 17,
            (1, false, false) => 15,
            (1, true, true) => 204,
            (1, true, false) => 166,
            (_, false, true) => 9,
            (_, false, false) => 8,
            (_, true, true) => 102,
            (_, true, false) => 83,
        }
    }

    /// Executes a fill after the data word `value` was written normally.
    pub(crate) fn run_fill(&mut self, value: u16) {
        let len = self.regs.dma_length();
        match self.code & 0x0F {
            1 => {
                let byte = (value >> 8) as u8;
                for _ in 0..len {
                    self.mem.vram[usize::from(self.addr)] = byte;
                    self.advance();
                }
            }
            _ => {
                for _ in 0..len {
                    self.write_target(value);
                }
            }
        }
        self.regs.0[19] = 0;
        self.regs.0[20] = 0;
        self.dma_remaining = len;
        self.dma_kind = 1;
    }

    /// Executes a VRAM to VRAM copy.
    fn run_copy(&mut self) {
        let len = self.regs.dma_length();
        let mut src = u16::from(self.regs.0[21]) | (u16::from(self.regs.0[22]) << 8);
        for _ in 0..len {
            let byte = self.mem.vram[usize::from(src)];
            self.mem.vram[usize::from(self.addr)] = byte;
            src = src.wrapping_add(1);
            self.advance();
        }
        self.regs.0[21] = src as u8;
        self.regs.0[22] = (src >> 8) as u8;
        self.regs.0[19] = 0;
        self.regs.0[20] = 0;
        self.dma_remaining = len;
        self.dma_kind = 2;
    }

    /// Consumes one line of DMA bandwidth.
    pub(crate) fn dma_tick_line(&mut self) {
        if self.dma_remaining > 0 {
            let rate = self.dma_rate(self.dma_kind);
            self.dma_remaining = self.dma_remaining.saturating_sub(rate);
        }
    }
}
