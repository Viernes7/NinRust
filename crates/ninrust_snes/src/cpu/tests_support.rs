//! Flat 16 MiB test bus that records every cycle.

use super::{Cpu, CpuBus, Regs};

pub struct TestBus {
    pub mem: Vec<u8>,
    pub log: Vec<char>,
    pub nmi: bool,
    pub irq: bool,
}

impl TestBus {
    pub fn new() -> Self {
        Self {
            mem: vec![0; 1 << 24],
            log: Vec::new(),
            nmi: false,
            irq: false,
        }
    }

    pub fn load(&mut self, addr: u32, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.mem[addr as usize + i] = *b;
        }
    }
}

impl CpuBus for TestBus {
    fn read(&mut self, addr: u32) -> u8 {
        self.log.push('r');
        self.mem[addr as usize & 0xFF_FFFF]
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.log.push('w');
        self.mem[addr as usize & 0xFF_FFFF] = value;
    }
    fn idle(&mut self) {
        self.log.push('i');
    }
    fn nmi_pending(&mut self) -> bool {
        std::mem::take(&mut self.nmi)
    }
    fn irq_line(&self) -> bool {
        self.irq
    }
}

/// CPU at `$00:8000` with the program loaded; `native` selects 16-bit registers.
pub fn setup(prog: &[u8], native: bool) -> (Cpu, TestBus) {
    let mut bus = TestBus::new();
    bus.load(0x8000, prog);
    let mut cpu = Cpu::new();
    cpu.set_regs(Regs {
        pc: 0x8000,
        s: 0x01FF,
        p: if native { 0x00 } else { 0x34 },
        e: !native,
        ..Regs::default()
    });
    (cpu, bus)
}
