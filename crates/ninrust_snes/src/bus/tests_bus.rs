//! Bus tests with a synthetic LoROM cartridge.

use super::*;
use crate::cpu::bus::CpuBus;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Builds a 256 KiB LoROM image with a valid header.
fn rom() -> Vec<u8> {
    let mut rom: Vec<u8> = (0..256 * 1024).map(|i| (i % 251) as u8).collect();
    let h = &mut rom[0x7FC0..0x8000];
    h[..0x15].copy_from_slice(b"BUS TEST ROM         ");
    h[0x15] = 0x20;
    h[0x16] = 0;
    h[0x17] = 0x08;
    h[0x18] = 0;
    h[0x19] = 1;
    h[0x1C..0x1E].copy_from_slice(&0x1234u16.to_le_bytes());
    h[0x1E..0x20].copy_from_slice(&(!0x1234u16).to_le_bytes());
    h[0x3C..0x3E].copy_from_slice(&0x8000u16.to_le_bytes());
    rom
}

fn bus() -> Bus {
    Bus::new(Cartridge::new(&rom()).expect("cartridge"), false)
}

/// MCLK charged by one read of `addr`.
fn cost(b: &mut Bus, addr: u32) -> u64 {
    let t = b.mclk_total;
    b.read(addr);
    b.mclk_total - t
}

#[test]
fn wram_mirrors() {
    let mut b = bus();
    b.write(0x7E_0000, 0x11);
    assert_eq!(b.read(0x00_0000), 0x11);
    b.write(0x80_1FFF, 0x22);
    assert_eq!(b.read(0x7E_1FFF), 0x22);
    b.write(0x7F_FFFF, 0x33);
    assert_eq!(b.wram[0x1FFFF], 0x33);
}

#[test]
fn wram_port_autoincrements() {
    let mut b = bus();
    b.write(0x2181, 0x00);
    b.write(0x2182, 0x10);
    b.write(0x2183, 0x01);
    for v in [1, 2, 3] {
        b.write(0x2180, v);
    }
    assert_eq!(&b.wram[0x11000..0x11003], &[1, 2, 3]);
    b.write(0x2181, 0x00);
    b.write(0x2182, 0x10);
    b.write(0x2183, 0x01);
    assert_eq!(b.read(0x2180), 1);
    assert_eq!(b.read(0x2180), 2);
}

#[test]
fn access_costs() {
    let mut b = bus();
    assert_eq!(cost(&mut b, 0x00_8000), 8);
    assert_eq!(cost(&mut b, 0x00_0000), 8);
    assert_eq!(cost(&mut b, 0x00_2100), 6);
    assert_eq!(cost(&mut b, 0x00_4016), 12);
    assert_eq!(cost(&mut b, 0x00_4210), 6);
    assert_eq!(cost(&mut b, 0x7E_0000), 8);
    assert_eq!(cost(&mut b, 0xC0_0000), 8);
    assert_eq!(cost(&mut b, 0x80_8000), 8);
    b.write(0x420D, 1);
    assert_eq!(cost(&mut b, 0xC0_0000), 6);
    assert_eq!(cost(&mut b, 0x80_8000), 6);
    assert_eq!(cost(&mut b, 0x7E_0000), 8);
    assert_eq!(cost(&mut b, 0x00_8000), 8);
    let t = b.mclk_total;
    b.idle();
    assert_eq!(b.mclk_total - t, 6);
}

#[test]
fn open_bus_returns_mdr() {
    let mut b = bus();
    b.write(0x7E_0000, 0x5A);
    assert_eq!(b.read(0x00_2000), 0x5A);
    assert_eq!(b.read(0x00_2184), 0x5A);
}

#[test]
fn dma_wram_to_vram() {
    let mut b = bus();
    b.wram[0x100..0x104].copy_from_slice(&[0x12, 0x34, 0x56, 0x78]);
    b.write(0x2115, 0x80);
    b.write(0x2116, 0);
    b.write(0x2117, 0);
    b.write(0x4300, 0x01);
    b.write(0x4301, 0x18);
    b.write(0x4302, 0x00);
    b.write(0x4303, 0x01);
    b.write(0x4304, 0x7E);
    b.write(0x4305, 4);
    b.write(0x4306, 0);
    let t = b.mclk_total;
    b.write(0x420B, 1);
    let spent = b.mclk_total - t;
    // Write access (6) + header 16 + channel 8 + 4 bytes * 8.
    assert_eq!(spent, 6 + 16 + 8 + 32);
    let vram = &b.ppu.mem().vram;
    assert_eq!(vram[0], 0x3412);
    assert_eq!(vram[1], 0x7856);
}

#[test]
fn apu_ports_and_mirrors() {
    let mut b = bus();
    b.add_time(200_000);
    assert_eq!(b.read(0x2140), 0xAA);
    assert_eq!(b.read(0x2145), 0xBB);
    assert_eq!(b.read(0x217C), 0xAA);
    b.write(0x2141, 0x7F);
}

/// Counts the SPC cycles delivered for `mclk` master cycles in steps of `step`.
fn spc_cycles(pal: bool, mclk: u64, step: u32) -> u64 {
    let mut b = Bus::new(Cartridge::new(&rom()).expect("cartridge"), pal);
    let mut done = 0u64;
    while done < mclk {
        let s = u64::from(step).min(mclk - done);
        b.add_time(s as u32);
        done += s;
        // Mirror of the accumulator, observed through the bus fields.
        b.catch_up_apu();
    }
    // Total delivered = floor(mclk_total * 1_024_000 / hz), the remainder is in `apu_acc`.
    let hz = if pal { 21_281_370 } else { 21_477_272 };
    (b.mclk_total * 1_024_000 - b.apu_acc) / hz
}

#[test]
fn apu_accumulator_rate() {
    for step in [1364, 7, 4096] {
        let n = spc_cycles(false, 21_477_272, step);
        assert!(n.abs_diff(1_024_000) <= 1, "step {step}: {n}");
    }
    let p = spc_cycles(true, 21_281_370, 1364);
    assert!(p.abs_diff(1_024_000) <= 1, "{p}");
}

#[test]
fn hv_latch_from_wrio() {
    let mut b = bus();
    b.write(0x4201, 0xFF);
    b.begin_line(5);
    b.add_time(400);
    b.write(0x4201, 0x00);
    b.write(0x4201, 0xFF);
    // Status read clears the latch flag; bit 6 tells it was set first.
    let mut b2 = bus();
    b2.write(0x4201, 0xFF);
    assert_eq!(b2.read(0x213F) & 0x40, 0);
    assert_eq!(b.read(0x213F) & 0x40, 0x40);
}

#[test]
fn begin_line_charges_refresh_and_keeps_line_length() {
    let mut b = bus();
    b.begin_line(0);
    assert_eq!(b.mclk_in_line, 40);
    b.add_time(1400);
    b.begin_line(1);
    assert_eq!(b.mclk_in_line, 40 + 76);
    assert_eq!(b.mclk_total, 40 + 1400 + 40);
}

#[test]
fn state_round_trip() {
    let mut a = bus();
    a.write(0x7E_1234, 0x99);
    a.write(0x2181, 0x34);
    a.add_time(5000);
    a.catch_up_apu();
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = bus();
    let mut r = StateReader::new(&bytes);
    b.load_state(&mut r).expect("load");
    assert_eq!(b.wram[0x1234], 0x99);
    assert_eq!(b.mclk_total, a.mclk_total);
    assert_eq!(b.wram_addr, a.wram_addr);
    assert!(r.is_finished());
}
