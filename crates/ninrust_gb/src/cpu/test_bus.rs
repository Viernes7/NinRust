//! Flat 64 KiB test bus with cycle counting (tests only).

use super::{Cpu, CpuBus};

/// Origin of test programs.
pub const ORG: u16 = 0xC000;

/// Simple bus: RAM plus IE/IF fields; every access costs one cycle.
pub struct TestBus {
    pub mem: Box<[u8; 0x10000]>,
    pub cycles: u64,
    pub ie: u8,
    pub if_: u8,
    /// Value returned by `speed_switch`.
    pub switch_result: bool,
    /// Number of `speed_switch` calls.
    pub switch_calls: u32,
}

impl TestBus {
    pub fn new() -> Self {
        Self {
            mem: Box::new([0; 0x10000]),
            cycles: 0,
            ie: 0,
            if_: 0,
            switch_result: false,
            switch_calls: 0,
        }
    }
}

impl CpuBus for TestBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.cycles += 1;
        match addr {
            0xFF0F => self.if_,
            0xFFFF => self.ie,
            _ => self.mem[addr as usize],
        }
    }
    fn write(&mut self, addr: u16, value: u8) {
        self.cycles += 1;
        match addr {
            0xFF0F => self.if_ = value,
            0xFFFF => self.ie = value,
            _ => self.mem[addr as usize] = value,
        }
    }
    fn tick(&mut self) {
        self.cycles += 1;
    }
    fn pending_interrupts(&self) -> u8 {
        self.ie & self.if_ & 0x1F
    }
    fn acknowledge_interrupt(&mut self, bit: u8) {
        self.if_ &= !bit;
    }
    fn speed_switch(&mut self) -> bool {
        self.switch_calls += 1;
        self.switch_result
    }
}

/// Builds a CPU at `ORG` (SP=0xD000, HL=0xC800, flags clear) and a bus holding `prog`.
pub fn setup(prog: &[u8]) -> (Cpu, TestBus) {
    let mut cpu = Cpu::new();
    cpu.regs.pc = ORG;
    cpu.regs.sp = 0xD000;
    cpu.regs.f = 0;
    cpu.regs.set_hl(0xC800);
    let mut bus = TestBus::new();
    bus.mem[ORG as usize..ORG as usize + prog.len()].copy_from_slice(prog);
    (cpu, bus)
}

/// Runs one step and returns the M-cycles it consumed.
pub fn step_cycles(cpu: &mut Cpu, bus: &mut TestBus) -> u64 {
    let before = bus.cycles;
    cpu.step(bus);
    bus.cycles - before
}
