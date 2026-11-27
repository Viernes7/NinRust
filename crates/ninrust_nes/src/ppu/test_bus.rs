//! Test double for [`PpuBus`]: 16 KiB flat memory that records every access.

use super::Ppu;
use super::bus::{FetchKind, PpuBus};

/// Flat 16 KiB PPU memory with an access log.
#[derive(Debug, Clone)]
pub(crate) struct TestBus {
    /// Backing memory (addresses wrap at 16 KiB).
    pub mem: Vec<u8>,
    /// Every `ppu_read` as (address, kind).
    pub reads: Vec<(u16, FetchKind)>,
    /// Every `ppu_write` as (address, value).
    pub writes: Vec<(u16, u8)>,
    /// Every `set_address` call.
    pub address_sets: Vec<u16>,
}

impl TestBus {
    /// Creates a zero-filled bus with empty logs.
    pub fn new() -> Self {
        Self {
            mem: vec![0; 0x4000],
            reads: Vec::new(),
            writes: Vec::new(),
            address_sets: Vec::new(),
        }
    }
}

impl PpuBus for TestBus {
    fn ppu_read(&mut self, addr: u16, kind: FetchKind) -> u8 {
        self.reads.push((addr, kind));
        self.mem
            .get(usize::from(addr & 0x3FFF))
            .copied()
            .unwrap_or(0)
    }

    fn ppu_write(&mut self, addr: u16, value: u8) {
        self.writes.push((addr, value));
        if let Some(m) = self.mem.get_mut(usize::from(addr & 0x3FFF)) {
            *m = value;
        }
    }

    fn set_address(&mut self, addr: u16) {
        self.address_sets.push(addr);
    }
}

/// Ticks `n` dots.
pub(crate) fn run_dots(ppu: &mut Ppu, bus: &mut TestBus, n: usize) {
    for _ in 0..n {
        ppu.tick(bus);
    }
}

/// Ticks until the next dot to process is (`line`, `dot`).
pub(crate) fn run_to(ppu: &mut Ppu, bus: &mut TestBus, line: u16, dot: u16) {
    let mut guard = 0;
    while ppu.scanline() != line || ppu.dot() != dot {
        ppu.tick(bus);
        guard += 1;
        assert!(guard < 300_000, "position {line}/{dot} never reached");
    }
}

/// Ticks until `frame_count()` reaches `frames`.
pub(crate) fn run_to_frame(ppu: &mut Ppu, bus: &mut TestBus, frames: u64) {
    while ppu.frame_count() < frames {
        ppu.tick(bus);
    }
}
