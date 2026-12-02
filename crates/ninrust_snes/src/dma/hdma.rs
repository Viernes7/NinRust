//! HDMA: per-line table-driven transfers.

use super::DmaBus;
use super::channel::Channel;
use super::controller::{Dma, PER_BYTE, PER_CHANNEL};

/// MCLK charged per line (or init) when any channel takes part.
const HDMA_HEADER: u32 = 18;

impl Dma {
    /// Frame-start initialisation: loads the first table entry of enabled
    /// channels. Returns the MCLK consumed.
    pub fn hdma_init(&mut self, bus: &mut dyn DmaBus) -> u32 {
        let mask = self.hdma_enable;
        let mut mclk = 0;
        for i in 0..8 {
            let c = &mut self.ch[i];
            c.hdma_active = false;
            c.do_transfer = false;
            if mask & (1 << i) == 0 {
                continue;
            }
            c.a2a = c.a1t;
            c.hdma_active = true;
            mclk += PER_CHANNEL + PER_BYTE * load_entry(c, bus);
        }
        if mask == 0 { 0 } else { mclk + HDMA_HEADER }
    }

    /// Runs HDMA for the current line. Returns the MCLK consumed.
    pub fn hdma_line(&mut self, bus: &mut dyn DmaBus) -> u32 {
        let mask = self.hdma_enable;
        let mut mclk = 0;
        let mut any = false;
        for i in 0..8 {
            let c = &mut self.ch[i];
            if mask & (1 << i) == 0 || !c.hdma_active {
                continue;
            }
            any = true;
            mclk += PER_CHANNEL;
            if c.do_transfer {
                mclk += PER_BYTE * transfer_line(c, bus);
            }
            // The hardware decrements the whole 8-bit counter, so the repeat flag is
            // the borrow target: a header of $80 (repeat, count 0) loses the flag
            // after the first line and counts 128 lines with a single transfer.
            c.nltr = c.nltr.wrapping_sub(1);
            c.do_transfer = c.nltr & 0x80 != 0;
            if c.nltr & 0x7F == 0 {
                mclk += PER_BYTE * load_entry(c, bus);
            }
        }
        if any { mclk + HDMA_HEADER } else { 0 }
    }
}

/// Reads one byte from the table, advancing the table pointer.
fn read_table(c: &mut Channel, bus: &mut dyn DmaBus) -> u8 {
    let v = bus.read_a((u32::from(c.a1b) << 16) | u32::from(c.a2a));
    c.a2a = c.a2a.wrapping_add(1);
    v
}

/// Loads the next line counter (and indirect address). Returns bytes read.
fn load_entry(c: &mut Channel, bus: &mut dyn DmaBus) -> u32 {
    c.nltr = read_table(c, bus);
    let mut n = 1;
    if c.nltr == 0 {
        c.hdma_active = false;
        c.do_transfer = false;
        return n;
    }
    if c.indirect() {
        let lo = read_table(c, bus);
        let hi = read_table(c, bus);
        c.das = u16::from(lo) | (u16::from(hi) << 8);
        n += 2;
    }
    c.do_transfer = true;
    n
}

/// Transfers the data of one line. Returns bytes moved.
fn transfer_line(c: &mut Channel, bus: &mut dyn DmaBus) -> u32 {
    let pat = c.pattern();
    for &off in pat {
        let a = if c.indirect() {
            let a = (u32::from(c.dasb) << 16) | u32::from(c.das);
            c.das = c.das.wrapping_add(1);
            a
        } else {
            let a = (u32::from(c.a1b) << 16) | u32::from(c.a2a);
            c.a2a = c.a2a.wrapping_add(1);
            a
        };
        c.transfer(bus, a, c.bbad.wrapping_add(off));
    }
    pat.len() as u32
}
