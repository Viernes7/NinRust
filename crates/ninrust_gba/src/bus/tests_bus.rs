//! Memory map, IO and open-bus tests.

use super::Bus;
use crate::cart::Cartridge;
use crate::cpu::{Access, CpuBus};

pub(super) fn rom_bytes(with_sram: bool) -> Vec<u8> {
    let mut rom = vec![0u8; 0x400];
    for (i, b) in rom.iter_mut().enumerate() {
        *b = (i * 7 + 1) as u8;
    }
    if with_sram {
        rom[0x200..0x209].copy_from_slice(b"SRAM_V113");
    }
    rom
}

pub(super) fn bus(with_sram: bool) -> Bus {
    Bus::new(Cartridge::new(&rom_bytes(with_sram)).unwrap(), 48_000)
}

const N: Access = Access::NonSeq;

#[test]
fn ram_mirrors() {
    let mut b = bus(false);
    b.write32(0x0200_0000, 0x1122_3344, N);
    assert_eq!(b.read32(0x0204_0000, N), 0x1122_3344);
    b.write8(0x0300_7FFC, 0xAB, N);
    assert_eq!(b.read8(0x03FF_FFFC, N), 0xAB);
    assert_eq!(b.read16(0x0300_FFFC, N), 0x00AB);
}

#[test]
fn sram_is_eight_bit() {
    let mut b = bus(true);
    b.write8(0x0E00_0010, 0x5A, N);
    assert_eq!(b.read16(0x0E00_0010, N), 0x5A5A);
    assert_eq!(b.read32(0x0E00_0010, N), 0x5A5A_5A5A);
    b.write32(0x0E00_0020, 0xAABB_CCDD, N);
    assert_eq!(b.read8(0x0E00_0020, N), 0xDD);
    b.write16(0x0E00_0030, 0x1234, N);
    assert_eq!(b.read8(0x0E00_0030, N), 0x34);
    b.write16(0x0E00_0041, 0x1234, N);
    assert_eq!(b.read8(0x0E00_0041, N), 0x12);
}

#[test]
fn bios_is_read_protected() {
    let mut b = bus(false);
    b.code_fetched(0x100, 0xE3A0_0001);
    let inside = b.read32(0x0, N);
    assert_eq!(inside, 0xE3A0_F302);
    b.code_fetched(0x0800_0000, 0xDEAD_BEEF);
    // Last code fetch outside the BIOS: the latch holds the last BIOS opcode fetched.
    assert_eq!(b.read32(0x0, N), 0xE3A0_0001);
    assert_eq!(b.read8(0x1, N), 0xE3A0_0001u32.to_le_bytes()[1]);
    b.write32(0x0, 0, N);
    b.code_fetched(0x4, 0);
    assert_eq!(b.read32(0x0, N), 0xE3A0_F302);
}

#[test]
fn open_bus_uses_last_fetch() {
    let mut b = bus(false);
    b.code_fetched(0x0800_0000, 0x1122_3344);
    assert_eq!(b.read32(0x0100_0000, N), 0x1122_3344);
    assert_eq!(b.read16(0x0100_0002, N), 0x1122);
    assert_eq!(b.read8(0x0100_0001, N), 0x33);
}

#[test]
fn io_32bit_split_low_first() {
    let mut b = bus(false);
    // DISPCNT (0x000) and DISPSTAT (0x004) are separate registers: a word write to 0x000
    // writes DISPCNT then the (read-only here) high half 0x002.
    b.write32(0x0400_0000, 0x0000_0403, N);
    assert_eq!(b.read16(0x0400_0000, N), 0x0403);
    b.write32(0x0400_0200, 0x0001_2001, N);
    assert_eq!(b.read16(0x0400_0200, N), 0x2001);
    assert_eq!(b.read32(0x0400_0200, N) & 0xFFFF, 0x2001);
    assert_eq!(b.read16(0x0400_0208, N), 0);
    b.write32(0x0400_0208, 1, N);
    assert_eq!(b.read16(0x0400_0208, N), 1);
}

#[test]
fn waitcnt_and_postflg() {
    let mut b = bus(false);
    assert_eq!(b.read8(0x0400_0300, N), 1);
    b.write16(0x0400_0204, 0x4317, N);
    assert_eq!(b.read16(0x0400_0204, N), 0x4317);
    b.write8(0x0400_0205, 0x00, N);
    assert_eq!(b.read16(0x0400_0204, N), 0x0017);
}

#[test]
fn haltcnt_halts() {
    let mut b = bus(false);
    assert!(!b.halted());
    b.write8(0x0400_0301, 0, N);
    assert!(b.halted());
}

#[test]
fn keypad_irq_fires_on_rising_edge() {
    use crate::irq::IRQ_KEYPAD;
    let mut b = bus(false);
    b.write16(0x0400_0132, 0x4001, N); // IRQ enable, A
    b.set_keys(0);
    b.tick(4);
    assert_eq!(b.irq.if_() & IRQ_KEYPAD, 0);
    b.set_keys(1);
    b.tick(4);
    assert_eq!(b.irq.if_() & IRQ_KEYPAD, IRQ_KEYPAD);
    b.irq.write_io16(0x202, IRQ_KEYPAD);
    b.tick(4);
    assert_eq!(b.irq.if_() & IRQ_KEYPAD, 0, "level held: no new edge");
}

#[test]
fn serial_start_raises_irq() {
    use crate::irq::IRQ_SERIAL;
    let mut b = bus(false);
    b.write16(0x0400_0128, 0xC083, N);
    assert_eq!(b.read16(0x0400_0128, N) & 0x80, 0);
    assert_eq!(b.irq.if_() & IRQ_SERIAL, IRQ_SERIAL);
}

#[test]
fn rom_and_vram_basic() {
    let mut b = bus(false);
    assert_eq!(b.read8(0x0800_0001, N), 8);
    assert_eq!(b.read16(0x0A00_0000, N), u16::from_le_bytes([1, 8]));
    b.write16(0x0600_0000, 0x1234, N);
    assert_eq!(b.read16(0x0600_0000, N), 0x1234);
    b.write16(0x0500_0002, 0x7FFF, N);
    assert_eq!(b.read16(0x0500_0402, N), 0x7FFF);
}
