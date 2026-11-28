//! Wait-state cycle counts.

use super::tests_bus::bus;
use crate::cpu::{Access, CpuBus};

const N: Access = Access::NonSeq;
const S: Access = Access::Seq;

fn cycles(f: impl FnOnce(&mut super::Bus)) -> u32 {
    let mut b = bus(false);
    f(&mut b);
    b.pending_cycles()
}

#[test]
fn internal_memories() {
    assert_eq!(
        cycles(|b| {
            let _ = b.read32(0x0300_0000, N);
        }),
        1
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read32(0x0400_0000, N);
        }),
        1
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0200_0000, N);
        }),
        3
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read32(0x0200_0000, N);
        }),
        6
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0600_0000, N);
        }),
        1
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read32(0x0500_0000, N);
        }),
        2
    );
    assert_eq!(cycles(|b| b.idle(3)), 3);
}

#[test]
fn rom_default_waits() {
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0800_0000, N);
        }),
        5
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0800_0002, S);
        }),
        3
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read32(0x0800_0000, N);
        }),
        5 + 3
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read32(0x0800_0004, S);
        }),
        3 + 3
    );
    // 0x20000 boundary: a Seq access there is non-sequential.
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0802_0000, S);
        }),
        5
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0A00_0000, N);
        }),
        5
    );
    assert_eq!(
        cycles(|b| {
            let _ = b.read16(0x0A00_0002, S);
        }),
        5
    );
}

#[test]
fn rom_configured_waits_and_prefetch() {
    let mut b = bus(false);
    b.write16(0x0400_0204, 0x0014, N); // WS0: N=3 waits, S=1 wait
    b.pending = 0;
    let _ = b.read16(0x0800_0000, N);
    assert_eq!(b.pending_cycles(), 4);
    b.write16(0x0400_0204, 0x0010, N);
    b.pending = 0;
    let _ = b.read16(0x0800_0002, S);
    assert_eq!(b.pending_cycles(), 2);
    b.write16(0x0400_0204, 0x4010, N);
    b.pending = 0;
    let _ = b.read16(0x0800_0002, S);
    assert_eq!(b.pending_cycles(), 1);
}

#[test]
fn sram_waits() {
    let mut b = bus(true);
    let _ = b.read8(0x0E00_0000, N);
    assert_eq!(b.pending_cycles(), 5);
    b.write16(0x0400_0204, 0x0003, N);
    b.pending = 0;
    let _ = b.read8(0x0E00_0000, N);
    assert_eq!(b.pending_cycles(), 9);
}
