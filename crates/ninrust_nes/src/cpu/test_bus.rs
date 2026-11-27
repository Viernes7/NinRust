//! Flat 64 KiB test bus that records every access.

use super::Cpu;
use super::bus::{CpuBus, InterruptLines};

/// One recorded bus access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    /// Address.
    pub addr: u16,
    /// Value read or written.
    pub value: u8,
    /// True for a write.
    pub write: bool,
}

/// Flat RAM bus with an access log and scriptable interrupt lines.
pub struct TestBus {
    /// Memory.
    pub mem: Vec<u8>,
    /// Recorded accesses.
    pub log: Vec<Access>,
    lines: InterruptLines,
    polled: InterruptLines,
    schedule: Vec<(u64, InterruptLines)>,
    count: u64,
    /// Number of `acknowledge_nmi` calls.
    pub acks: u32,
}

impl TestBus {
    /// Creates a zeroed bus.
    pub fn new() -> Self {
        Self {
            mem: vec![0; 0x1_0000],
            log: Vec::new(),
            lines: InterruptLines::default(),
            polled: InterruptLines::default(),
            schedule: Vec::new(),
            count: 0,
            acks: 0,
        }
    }

    /// Copies bytes into memory.
    pub fn load(&mut self, addr: u16, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.mem[usize::from(addr).wrapping_add(i) & 0xFFFF] = *b;
        }
    }

    /// Sets a little-endian vector.
    pub fn set_vector(&mut self, addr: u16, target: u16) {
        self.load(addr, &target.to_le_bytes());
    }

    /// Sets the interrupt lines immediately (seen by the next poll).
    pub fn set_lines(&mut self, nmi: bool, irq: bool) {
        self.lines = InterruptLines { nmi, irq };
        self.polled = self.lines;
    }

    /// Changes the lines during access number `cycle` (counted from the
    /// creation of the bus, 1-based); `interrupts()` shows the new value
    /// only after the following access.
    pub fn schedule_lines(&mut self, cycle: u64, nmi: bool, irq: bool) {
        self.schedule.push((cycle, InterruptLines { nmi, irq }));
    }

    /// Clears the access log.
    pub fn clear_log(&mut self) {
        self.log.clear();
    }

    /// Log as `(addr, value, write)` tuples.
    pub fn trace(&self) -> Vec<(u16, u8, bool)> {
        self.log
            .iter()
            .map(|a| (a.addr, a.value, a.write))
            .collect()
    }

    fn tick(&mut self) {
        self.polled = self.lines;
        self.count += 1;
        let n = self.count;
        for (at, l) in &self.schedule {
            if *at == n {
                self.lines = *l;
            }
        }
    }
}

impl Default for TestBus {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuBus for TestBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.tick();
        let value = self.mem[usize::from(addr)];
        self.log.push(Access {
            addr,
            value,
            write: false,
        });
        value
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.tick();
        self.mem[usize::from(addr)] = value;
        self.log.push(Access {
            addr,
            value,
            write: true,
        });
    }

    fn interrupts(&self) -> InterruptLines {
        self.polled
    }

    fn acknowledge_nmi(&mut self) {
        self.acks += 1;
        self.lines.nmi = false;
        self.polled.nmi = false;
    }
}

/// Program start address used by [`setup`].
pub const START: u16 = 0x0200;

/// Builds a CPU (PC = $0200, SP = $FD, P = $24) and a bus holding `program`
/// at $0200, with NMI vector $0300 and IRQ vector $0400.
pub fn setup(program: &[u8]) -> (Cpu, TestBus) {
    let mut bus = TestBus::new();
    bus.load(START, program);
    bus.set_vector(0xFFFA, 0x0300);
    bus.set_vector(0xFFFC, START);
    bus.set_vector(0xFFFE, 0x0400);
    let mut cpu = Cpu::new();
    let r = cpu.registers_mut();
    r.pc = START;
    r.sp = 0xFD;
    r.p = 0x24;
    (cpu, bus)
}

/// Runs one instruction and returns the number of cycles it took.
pub fn step_cycles(cpu: &mut Cpu, bus: &mut TestBus) -> u64 {
    let before = cpu.cycles();
    cpu.step(bus);
    cpu.cycles() - before
}
