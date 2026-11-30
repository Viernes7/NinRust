//! Flat 16 MB bus used by unit tests and the SingleStepTests runner.

use super::bus::M68kBus;

/// Flat byte-addressable memory with a settable interrupt level.
pub struct FlatBus {
    /// Backing memory (16 MB).
    pub mem: Vec<u8>,
    /// Interrupt level reported to the CPU.
    pub irq: u8,
    /// Levels acknowledged by the CPU, in order.
    pub acks: Vec<u8>,
}

impl Default for FlatBus {
    fn default() -> Self {
        Self::new()
    }
}

impl FlatBus {
    /// Creates a zero-filled bus.
    pub fn new() -> Self {
        Self {
            mem: vec![0; 1 << 24],
            irq: 0,
            acks: Vec::new(),
        }
    }

    /// Stores a big-endian word.
    pub fn put16(&mut self, addr: u32, v: u16) {
        let a = (addr & 0xFF_FFFF) as usize;
        self.mem[a] = (v >> 8) as u8;
        self.mem[a + 1] = v as u8;
    }

    /// Stores a big-endian long.
    pub fn put32(&mut self, addr: u32, v: u32) {
        self.put16(addr, (v >> 16) as u16);
        self.put16(addr + 2, v as u16);
    }

    /// Stores a program (sequence of words) at `addr`.
    pub fn load_words(&mut self, addr: u32, words: &[u16]) {
        for (i, w) in words.iter().enumerate() {
            self.put16(addr + 2 * i as u32, *w);
        }
    }

    /// Reads a big-endian word.
    pub fn get16(&self, addr: u32) -> u16 {
        let a = (addr & 0xFF_FFFF) as usize;
        (u16::from(self.mem[a]) << 8) | u16::from(self.mem[a + 1])
    }

    /// Reads a big-endian long.
    pub fn get32(&self, addr: u32) -> u32 {
        (u32::from(self.get16(addr)) << 16) | u32::from(self.get16(addr + 2))
    }
}

impl M68kBus for FlatBus {
    fn read8(&mut self, addr: u32) -> u8 {
        self.mem[(addr & 0xFF_FFFF) as usize]
    }

    fn read16(&mut self, addr: u32) -> u16 {
        self.get16(addr)
    }

    fn write8(&mut self, addr: u32, value: u8) {
        self.mem[(addr & 0xFF_FFFF) as usize] = value;
    }

    fn write16(&mut self, addr: u32, value: u16) {
        self.put16(addr, value);
    }

    fn interrupt_level(&self) -> u8 {
        self.irq
    }

    fn acknowledge_interrupt(&mut self, level: u8) {
        self.acks.push(level);
    }
}

/// Builds a supervisor-mode CPU at 0x1000 with the program loaded and vectors 2..=47 pointing to 0x4000.
#[cfg(test)]
pub(crate) fn setup(words: &[u16]) -> (super::M68k, FlatBus) {
    let mut bus = FlatBus::new();
    bus.load_words(0x1000, words);
    for v in 2..48u32 {
        bus.put32(v * 4, 0x4000);
    }
    let mut cpu = super::M68k::new();
    cpu.set_pc(0x1000);
    cpu.set_sr(0x2000);
    cpu.set_ssp(0x8000);
    cpu.set_usp(0x7000);
    (cpu, bus)
}
