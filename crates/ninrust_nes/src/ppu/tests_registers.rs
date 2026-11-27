//! $2000-$2007 behavior: loopy registers, $2007 buffering, palette, OAM.

use super::Ppu;
use super::bus::FetchKind;
use super::test_bus::TestBus;

fn setup() -> (Ppu, TestBus) {
    (Ppu::new(), TestBus::new())
}

fn set_address(ppu: &mut Ppu, bus: &mut TestBus, addr: u16) {
    ppu.cpu_write(0x2006, (addr >> 8) as u8, bus);
    ppu.cpu_write(0x2006, addr as u8, bus);
}

#[test]
fn scroll_writes_follow_the_wiki_example() {
    let (mut ppu, mut bus) = setup();
    ppu.cpu_write(0x2000, 0x00, &mut bus);
    ppu.cpu_write(0x2005, 0x7D, &mut bus);
    assert_eq!(ppu.t, 0x000F);
    assert_eq!(ppu.x, 5);
    assert!(ppu.w);
    ppu.cpu_write(0x2005, 0x5E, &mut bus);
    assert_eq!(ppu.t, 0x616F);
    assert!(!ppu.w);
    ppu.cpu_write(0x2000, 0x03, &mut bus);
    assert_eq!(ppu.t & 0x0C00, 0x0C00);
}

#[test]
fn address_writes_load_v_and_notify_the_bus() {
    let (mut ppu, mut bus) = setup();
    ppu.cpu_write(0x2006, 0xFF, &mut bus);
    assert_eq!(ppu.t & 0x4000, 0);
    assert!(bus.address_sets.is_empty());
    ppu.cpu_write(0x2006, 0xF0, &mut bus);
    assert_eq!(ppu.t, 0x3FF0);
    assert_eq!(ppu.v, 0x3FF0);
    assert_eq!(bus.address_sets, vec![0x3FF0]);
}

#[test]
fn data_reads_are_buffered_and_increment_by_one() {
    let (mut ppu, mut bus) = setup();
    bus.mem[0x2000] = 0x11;
    bus.mem[0x2001] = 0x22;
    set_address(&mut ppu, &mut bus, 0x2000);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x00);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x11);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x22);
    assert_eq!(ppu.v, 0x2003);
    assert!(bus.reads.iter().all(|r| r.1 == FetchKind::Cpu));
    assert_eq!(bus.address_sets.last(), Some(&0x2003));
}

#[test]
fn data_access_increments_by_32_when_ctrl_bit_2_is_set() {
    let (mut ppu, mut bus) = setup();
    ppu.cpu_write(0x2000, 0x04, &mut bus);
    bus.mem[0x2000] = 1;
    bus.mem[0x2020] = 2;
    set_address(&mut ppu, &mut bus, 0x2000);
    ppu.cpu_read(0x2007, &mut bus);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 1);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 2);
    assert_eq!(ppu.v, 0x2060);
    ppu.cpu_write(0x2007, 0x55, &mut bus);
    assert_eq!(bus.writes, vec![(0x2060, 0x55)]);
}

#[test]
fn palette_reads_are_direct_and_mirror_3f10() {
    let (mut ppu, mut bus) = setup();
    bus.mem[0x2F00] = 0x77;
    set_address(&mut ppu, &mut bus, 0x3F10);
    ppu.cpu_write(0x2007, 0x21, &mut bus);
    set_address(&mut ppu, &mut bus, 0x3F04);
    ppu.cpu_write(0x2007, 0x16, &mut bus);
    assert!(bus.writes.is_empty());
    set_address(&mut ppu, &mut bus, 0x3F00);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x21);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x00);
    set_address(&mut ppu, &mut bus, 0x3F14);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x16);
    assert_eq!(ppu.palette[4], 0x16);
    // The buffer holds the nametable byte underneath ($2F00).
    set_address(&mut ppu, &mut bus, 0x3F00);
    ppu.cpu_read(0x2007, &mut bus);
    set_address(&mut ppu, &mut bus, 0x2000);
    assert_eq!(ppu.cpu_read(0x2007, &mut bus), 0x77);
}

#[test]
fn write_only_registers_return_the_open_bus_latch() {
    let (mut ppu, mut bus) = setup();
    ppu.cpu_write(0x2000, 0x5A, &mut bus);
    assert_eq!(ppu.cpu_read(0x2000, &mut bus), 0x5A);
    assert_eq!(ppu.cpu_read(0x2005, &mut bus), 0x5A);
    assert_eq!(ppu.cpu_read(0x2002, &mut bus), 0x1A);
}

#[test]
fn oam_data_and_dma_writes_advance_the_address() {
    let (mut ppu, mut bus) = setup();
    ppu.cpu_write(0x2003, 0x10, &mut bus);
    ppu.cpu_write(0x2004, 0xAA, &mut bus);
    ppu.write_oam_dma(0xBB);
    ppu.write_oam_dma(0xFF);
    assert_eq!(ppu.oam[0x10], 0xAA);
    assert_eq!(ppu.oam[0x11], 0xBB);
    ppu.cpu_write(0x2003, 0x11, &mut bus);
    assert_eq!(ppu.cpu_read(0x2004, &mut bus), 0xBB);
    ppu.cpu_write(0x2003, 0x12, &mut bus);
    assert_eq!(ppu.cpu_read(0x2004, &mut bus), 0xE3);
}
