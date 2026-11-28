//! Flat RAM bus that records cycles, for unit tests.

use super::{Access, Cpu, CpuBus};

const SIZE: usize = 0x1_0000;

/// 64 KiB RAM (wrapping) counting N, S and I cycles.
pub struct TestBus {
    pub mem: Vec<u8>,
    pub n: u32,
    pub s: u32,
    pub i: u32,
    pub irq: bool,
}

impl TestBus {
    pub fn new() -> Self {
        TestBus {
            mem: vec![0; SIZE],
            n: 0,
            s: 0,
            i: 0,
            irq: false,
        }
    }

    pub fn put32(&mut self, addr: u32, v: u32) {
        for k in 0..4 {
            self.mem[(addr as usize + k) % SIZE] = (v >> (8 * k)) as u8;
        }
    }

    pub fn get32(&self, addr: u32) -> u32 {
        (0..4).fold(0, |a, k| {
            a | u32::from(self.mem[(addr as usize + k) % SIZE]) << (8 * k)
        })
    }

    pub fn reset_counters(&mut self) {
        self.n = 0;
        self.s = 0;
        self.i = 0;
    }

    fn count(&mut self, a: Access) {
        match a {
            Access::NonSeq => self.n += 1,
            Access::Seq => self.s += 1,
        }
    }
}

impl CpuBus for TestBus {
    fn read8(&mut self, addr: u32, a: Access) -> u8 {
        self.count(a);
        self.mem[addr as usize % SIZE]
    }
    fn read16(&mut self, addr: u32, a: Access) -> u16 {
        self.count(a);
        self.get32(addr) as u16
    }
    fn read32(&mut self, addr: u32, a: Access) -> u32 {
        self.count(a);
        self.get32(addr)
    }
    fn write8(&mut self, addr: u32, v: u8, a: Access) {
        self.count(a);
        self.mem[addr as usize % SIZE] = v;
    }
    fn write16(&mut self, addr: u32, v: u16, a: Access) {
        let addr = addr & !1; // like the real bus, align here
        self.count(a);
        self.mem[addr as usize % SIZE] = v as u8;
        self.mem[(addr as usize + 1) % SIZE] = (v >> 8) as u8;
    }
    fn write32(&mut self, addr: u32, v: u32, a: Access) {
        let addr = addr & !3;
        self.count(a);
        self.put32(addr, v);
    }
    fn idle(&mut self, cycles: u32) {
        self.i += cycles;
    }
    fn irq_pending(&self) -> bool {
        self.irq
    }
}

/// Build a System-mode CPU at address 0 with `words` loaded there.
pub fn setup(words: &[u32]) -> (Cpu, TestBus) {
    let mut bus = TestBus::new();
    for (i, w) in words.iter().enumerate() {
        bus.put32(4 * i as u32, *w);
    }
    let mut cpu = Cpu::new();
    cpu.set_cpsr(0x1F);
    cpu.set_pc_arm(0);
    (cpu, bus)
}

/// Run `n` steps.
pub fn run(cpu: &mut Cpu, bus: &mut TestBus, n: usize) {
    for _ in 0..n {
        cpu.step(bus);
    }
}

/// Data-processing encoding (condition AL), operand 2 given raw.
pub fn dp(opc: u32, s: u32, rn: u32, rd: u32, op2: u32) -> u32 {
    0xE000_0000 | opc << 21 | s << 20 | rn << 16 | rd << 12 | op2
}

/// Immediate operand 2 with rotate field.
pub fn imm(rot: u32, v: u32) -> u32 {
    0x0200_0000 | rot << 8 | v
}
