//! General-purpose DMA tests.

use super::{Dma, DmaBus};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Test bus: 24-bit A-bus memory plus a log of B-bus writes.
pub(super) struct TestBus {
    pub mem: Vec<u8>,
    pub b_writes: Vec<(u8, u8)>,
    pub a_writes: Vec<(u32, u8)>,
    pub b_value: u8,
}

impl TestBus {
    pub fn new() -> Self {
        Self {
            mem: vec![0; 0x20000],
            b_writes: Vec::new(),
            a_writes: Vec::new(),
            b_value: 0,
        }
    }
}

impl DmaBus for TestBus {
    fn read_a(&mut self, addr: u32) -> u8 {
        self.mem[addr as usize % self.mem.len()]
    }
    fn write_a(&mut self, addr: u32, value: u8) {
        self.a_writes.push((addr, value));
    }
    fn read_b(&mut self, _reg: u8) -> u8 {
        self.b_value = self.b_value.wrapping_add(1);
        self.b_value
    }
    fn write_b(&mut self, reg: u8, value: u8) {
        self.b_writes.push((reg, value));
    }
}

fn setup(d: &mut Dma, ch: u16, ctrl: u8, bbad: u8, a: u16, count: u16) {
    let base = 0x4300 + ch * 16;
    d.write_reg(base, ctrl);
    d.write_reg(base + 1, bbad);
    d.write_reg(base + 2, a as u8);
    d.write_reg(base + 3, (a >> 8) as u8);
    d.write_reg(base + 4, 0);
    d.write_reg(base + 5, count as u8);
    d.write_reg(base + 6, (count >> 8) as u8);
}

#[test]
fn mode1_alternates_2118_2119() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x100..0x104].copy_from_slice(&[1, 2, 3, 4]);
    setup(&mut d, 0, 1, 0x18, 0x100, 4);
    let mclk = d.run_gdma(1, &mut bus);
    assert_eq!(
        bus.b_writes,
        vec![(0x18, 1), (0x19, 2), (0x18, 3), (0x19, 4)]
    );
    assert_eq!(mclk, 16 + 8 + 8 * 4);
    assert_eq!(d.read_reg(0x4305), 0);
    assert_eq!(d.read_reg(0x4302), 0x04);
}

#[test]
fn mode0_fixed_address() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x200] = 0x55;
    setup(&mut d, 3, 0x08, 0x04, 0x200, 3);
    d.run_gdma(1 << 3, &mut bus);
    assert_eq!(bus.b_writes, vec![(4, 0x55); 3]);
    assert_eq!(d.read_reg(0x4332), 0x00);
    assert_eq!(d.read_reg(0x4333), 0x02);
}

#[test]
fn decrement_and_modes_pattern() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x10..0x14].copy_from_slice(&[9, 8, 7, 6]);
    setup(&mut d, 0, 0x10 | 4, 0x10, 0x13, 4);
    d.run_gdma(1, &mut bus);
    assert_eq!(
        bus.b_writes,
        vec![(0x10, 6), (0x11, 7), (0x12, 8), (0x13, 9)]
    );
}

#[test]
fn b_to_a_direction() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    setup(&mut d, 1, 0x80, 0x80, 0x300, 3);
    d.run_gdma(2, &mut bus);
    assert_eq!(bus.a_writes, vec![(0x300, 1), (0x301, 2), (0x302, 3)]);
}

#[test]
fn zero_count_is_65536() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    setup(&mut d, 0, 0, 0x22, 0, 0);
    let mclk = d.run_gdma(1, &mut bus);
    assert_eq!(bus.b_writes.len(), 65536);
    assert_eq!(mclk, 16 + 8 + 8 * 65536);
}

#[test]
fn channels_run_in_order_and_cost_adds() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0] = 1;
    bus.mem[1] = 2;
    setup(&mut d, 5, 0, 0x50, 1, 1);
    setup(&mut d, 2, 0, 0x20, 0, 1);
    let mclk = d.run_gdma(0b0010_0100, &mut bus);
    assert_eq!(bus.b_writes, vec![(0x20, 1), (0x50, 2)]);
    assert_eq!(mclk, 16 + 2 * (8 + 8));
    assert_eq!(d.run_gdma(0, &mut bus), 0);
}

#[test]
fn free_registers_and_state_round_trip() {
    let mut d = Dma::new();
    d.write_reg(0x437B, 0x12);
    d.write_reg(0x437F, 0x34);
    assert_eq!(d.read_reg(0x437B), 0x12);
    assert_eq!(d.read_reg(0x437F), 0x34);
    setup(&mut d, 4, 0x41, 0x18, 0xBEEF, 0x1234);
    d.set_hdma_enable(0x81);
    let mut w = StateWriter::new();
    d.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut e = Dma::new();
    let mut r = StateReader::new(&bytes);
    e.load_state(&mut r).unwrap();
    assert_eq!(d, e);
}
