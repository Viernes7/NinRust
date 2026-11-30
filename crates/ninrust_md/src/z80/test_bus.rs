//! Flat 64 KiB test bus.

use super::Z80Bus;

/// RAM-only bus recording port writes.
pub struct TestBus {
    pub mem: Vec<u8>,
    pub int: bool,
    pub port_writes: Vec<(u16, u8)>,
    pub port_value: u8,
}

impl TestBus {
    /// Creates a zeroed bus.
    pub fn new() -> Self {
        Self {
            mem: vec![0; 0x10000],
            int: false,
            port_writes: Vec::new(),
            port_value: 0xFF,
        }
    }

    /// Copies `bytes` into memory at `addr`.
    pub fn load(&mut self, addr: u16, bytes: &[u8]) {
        let a = addr as usize;
        self.mem[a..a + bytes.len()].copy_from_slice(bytes);
    }
}

impl Z80Bus for TestBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, value: u8) {
        self.mem[addr as usize] = value;
    }
    fn port_in(&mut self, _port: u16) -> u8 {
        self.port_value
    }
    fn port_out(&mut self, port: u16, value: u8) {
        self.port_writes.push((port, value));
    }
    fn int_line(&self) -> bool {
        self.int
    }
}
