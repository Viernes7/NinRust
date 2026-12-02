//! HDMA tests.

use super::Dma;
use super::tests_dma::TestBus;

fn setup(d: &mut Dma, ctrl: u8, bbad: u8, table: u16) {
    d.write_reg(0x4300, ctrl);
    d.write_reg(0x4301, bbad);
    d.write_reg(0x4302, table as u8);
    d.write_reg(0x4303, (table >> 8) as u8);
    d.write_reg(0x4304, 0);
    d.write_reg(0x4307, 0);
    d.set_hdma_enable(1);
}

#[test]
fn direct_table_with_repeat_and_end() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    // 2 lines non-repeat (one transfer), then 2 lines repeat, then end.
    bus.mem[0x1000..0x1007].copy_from_slice(&[2, 0xAA, 0x82, 1, 2, 0, 0]);
    setup(&mut d, 0, 0x26, 0x1000);
    assert_eq!(d.hdma_init(&mut bus), 18 + 8 + 8);
    let mut counts = Vec::new();
    for _ in 0..6 {
        let before = bus.b_writes.len();
        d.hdma_line(&mut bus);
        counts.push(bus.b_writes.len() - before);
    }
    let vals: Vec<u8> = bus.b_writes.iter().map(|w| w.1).collect();
    assert_eq!(counts, vec![1, 0, 1, 1, 0, 0]);
    assert_eq!(vals, vec![0xAA, 1, 2]);
    assert_eq!(d.hdma_line(&mut bus), 0);
}

#[test]
fn hdma_line_cost() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x1000..0x1004].copy_from_slice(&[1, 5, 6, 0]);
    setup(&mut d, 1, 0x18, 0x1000);
    d.hdma_init(&mut bus);
    assert_eq!(d.hdma_line(&mut bus), 18 + 8 + 8 * 2 + 8);
    assert_eq!(bus.b_writes, vec![(0x18, 5), (0x19, 6)]);
}

#[test]
fn indirect_table() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    // Entry: 2 lines, data pointer $2000; end. Data: 7, 8.
    bus.mem[0x1000..0x1004].copy_from_slice(&[2, 0x00, 0x20, 0]);
    bus.mem[0x2000..0x2002].copy_from_slice(&[7, 8]);
    setup(&mut d, 0x40, 0x30, 0x1000);
    assert_eq!(d.hdma_init(&mut bus), 18 + 8 + 8 * 3);
    for _ in 0..3 {
        d.hdma_line(&mut bus);
    }
    assert_eq!(bus.b_writes, vec![(0x30, 7)]);
    assert_eq!(d.read_reg(0x4305), 0x01);
    assert_eq!(d.read_reg(0x4306), 0x20);
}

#[test]
fn indirect_repeat_reads_successive_bytes() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x1000..0x1004].copy_from_slice(&[0x83, 0x00, 0x20, 0]);
    bus.mem[0x2000..0x2003].copy_from_slice(&[7, 8, 9]);
    setup(&mut d, 0x40, 0x30, 0x1000);
    d.hdma_init(&mut bus);
    for _ in 0..4 {
        d.hdma_line(&mut bus);
    }
    let vals: Vec<u8> = bus.b_writes.iter().map(|w| w.1).collect();
    assert_eq!(vals, vec![7, 8, 9]);
}

#[test]
fn disabled_channels_do_nothing() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    assert_eq!(d.hdma_init(&mut bus), 0);
    assert_eq!(d.hdma_line(&mut bus), 0);
}

/// A header of `$80` (repeat flag, count 0) is a 128-line entry with ONE transfer:
/// the 8-bit counter borrows from the repeat flag. The next header follows the
/// single data byte (Contra III title screen: `$80 $0F` then `$01 $09` then end).
#[test]
fn header_0x80_is_one_transfer_for_128_lines() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x1000..0x1005].copy_from_slice(&[0x80, 0x0F, 0x01, 0x09, 0x00]);
    setup(&mut d, 0, 0x05, 0x1000);
    d.hdma_init(&mut bus);
    let mut per_line = Vec::new();
    for _ in 0..130 {
        let before = bus.b_writes.len();
        d.hdma_line(&mut bus);
        per_line.push(bus.b_writes.len() - before);
    }
    let vals: Vec<u8> = bus.b_writes.iter().map(|w| w.1).collect();
    assert_eq!(vals, vec![0x0F, 0x09]);
    assert_eq!(per_line[0], 1);
    assert!(per_line[1..128].iter().all(|&n| n == 0));
    assert_eq!(per_line[128], 1);
    assert_eq!(per_line[129], 0);
}

/// A repeat entry with count 1 (`$81`) is one transfer and one line.
#[test]
fn header_0x81_repeat_one_line() {
    let mut d = Dma::new();
    let mut bus = TestBus::new();
    bus.mem[0x1000..0x1005].copy_from_slice(&[0x81, 5, 0x81, 6, 0]);
    setup(&mut d, 0, 0x05, 0x1000);
    d.hdma_init(&mut bus);
    for _ in 0..3 {
        d.hdma_line(&mut bus);
    }
    let vals: Vec<u8> = bus.b_writes.iter().map(|w| w.1).collect();
    assert_eq!(vals, vec![5, 6]);
}
