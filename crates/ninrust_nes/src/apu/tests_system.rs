//! Tests for the frame counter, DMC, sampling and save states.

use super::Apu;
use super::tests::tick_n;
use ninrust_core::state_format::{StateReader, StateWriter};

#[test]
fn frame_irq_at_power_on() {
    let mut apu = Apu::new(48_000);
    tick_n(&mut apu, 29_828);
    assert!(!apu.irq_line());
    apu.tick();
    assert!(apu.irq_line());
    assert_eq!(apu.read_status() & 0x40, 0x40);
    assert_eq!(apu.read_status() & 0x40, 0, "read clears the flag");
}

#[test]
fn frame_irq_set_on_three_consecutive_cycles() {
    let mut apu = Apu::new(48_000);
    tick_n(&mut apu, 29_830);
    assert!(apu.irq_line());
    apu.read_status();
    apu.tick(); // first cycle of the next sequence still sets the flag
    assert!(apu.irq_line());
    apu.read_status();
    apu.tick();
    assert!(!apu.irq_line(), "a fourth cycle does not set it");
}

#[test]
fn frame_irq_after_4017_write() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4017, 0x00);
    tick_n(&mut apu, 3 + 29_827);
    assert!(!apu.irq_line());
    apu.tick();
    assert!(apu.irq_line());
}

#[test]
fn frame_irq_inhibit() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4017, 0x40);
    tick_n(&mut apu, 100_000);
    assert!(!apu.irq_line());
    let mut apu = Apu::new(48_000);
    tick_n(&mut apu, 30_000);
    assert!(apu.irq_line());
    apu.write(0x4017, 0x40);
    assert!(!apu.irq_line(), "setting the inhibit bit clears the flag");
}

#[test]
fn five_step_mode_no_irq_and_immediate_clock() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4015, 0x01);
    apu.write(0x4003, 3 << 3); // length 2
    apu.write(0x4017, 0x80);
    tick_n(&mut apu, 3);
    apu.write(0x4017, 0x80);
    tick_n(&mut apu, 4);
    assert_eq!(apu.read_status() & 1, 0, "two immediate half-frame clocks");
    tick_n(&mut apu, 100_000);
    assert!(!apu.irq_line());
}

/// Ticks until the DMC requests a byte, then delivers `value`; returns the address.
fn feed(apu: &mut Apu, value: u8) -> u16 {
    for _ in 0..2_000 {
        if let Some(addr) = apu.dmc_dma_request() {
            apu.dmc_dma_complete(value);
            return addr;
        }
        apu.tick();
    }
    panic!("no DMC request");
}

#[test]
fn dmc_request_after_enable_and_wrap() {
    let mut apu = Apu::new(48_000);
    assert_eq!(apu.dmc_dma_request(), None);
    apu.write(0x4010, 0x0F);
    apu.write(0x4012, 0xFF); // $FFC0
    apu.write(0x4013, 0x04); // 65 bytes
    apu.write(0x4015, 0x10);
    assert_eq!(apu.dmc_dma_request(), Some(0xFFC0));
    assert_eq!(apu.read_status() & 0x10, 0x10);
    for i in 0..64u16 {
        assert_eq!(feed(&mut apu, 0xAA), 0xFFC0 + i);
    }
    assert_eq!(feed(&mut apu, 0xAA), 0x8000);
    assert_eq!(apu.read_status() & 0x10, 0);
}

#[test]
fn dmc_irq_at_end_of_sample() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4010, 0x8F);
    apu.write(0x4013, 0x00);
    apu.write(0x4015, 0x10);
    feed(&mut apu, 0xFF);
    assert!(apu.irq_line());
    assert_eq!(apu.read_status() & 0x80, 0x80);
    apu.write(0x4015, 0x00);
    assert!(!apu.irq_line());

    let mut apu = Apu::new(48_000);
    apu.write(0x4010, 0x0F);
    apu.write(0x4013, 0x00);
    apu.write(0x4015, 0x10);
    feed(&mut apu, 0xFF);
    assert!(!apu.irq_line(), "IRQ disabled");
}

#[test]
fn dmc_loop_restarts_sample() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4010, 0x4F);
    apu.write(0x4012, 0x01);
    apu.write(0x4013, 0x00);
    apu.write(0x4015, 0x10);
    assert_eq!(feed(&mut apu, 0x55), 0xC040);
    assert_eq!(feed(&mut apu, 0x55), 0xC040);
    assert_eq!(apu.read_status() & 0x10, 0x10);
    assert!(!apu.irq_line());
}

#[test]
fn dmc_output_follows_sample_bits() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4010, 0x0F);
    apu.write(0x4011, 0x20);
    apu.write(0x4013, 0x00);
    apu.write(0x4015, 0x10);
    feed(&mut apu, 0xFF);
    tick_n(&mut apu, 54 * 24);
    assert!(apu.dmc.output() > 0x20);
}

#[test]
fn sample_count_per_frame() {
    let mut apu = Apu::new(48_000);
    tick_n(&mut apu, 29_781);
    let mut out = Vec::new();
    apu.drain_samples(&mut out);
    assert!((1598..=1602).contains(&out.len()), "got {}", out.len());
    assert_eq!(apu.sample_rate(), 48_000);
    apu.drain_samples(&mut out);
    assert!((1598..=1602).contains(&out.len()));
}

#[test]
fn silence_converges_to_zero() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4011, 0x40);
    tick_n(&mut apu, 300_000);
    let mut out = Vec::new();
    apu.drain_samples(&mut out);
    assert!(out.len() > 1000);
    assert!(out[out.len() - 200..].iter().all(|&s| s == 0));
    assert!(out.iter().any(|&s| s != 0), "the DC step is audible first");
}

fn busy_apu() -> Apu {
    let mut apu = Apu::new(44_100);
    apu.write(0x4015, 0x1F);
    apu.write(0x4000, 0xBF);
    apu.write(0x4002, 0x80);
    apu.write(0x4003, 0x10);
    apu.write(0x4004, 0x7F);
    apu.write(0x4005, 0x91);
    apu.write(0x4006, 0x40);
    apu.write(0x4007, 0x08);
    apu.write(0x4008, 0xFF);
    apu.write(0x400A, 0x30);
    apu.write(0x400B, 0x08);
    apu.write(0x400C, 0x3F);
    apu.write(0x400E, 0x04);
    apu.write(0x400F, 0x08);
    apu.write(0x4010, 0x0F);
    apu.write(0x4013, 0x02);
    apu
}

#[test]
fn audible_output_is_nonzero_and_deterministic() {
    let mut a = busy_apu();
    let mut b = busy_apu();
    tick_n(&mut a, 60_000);
    tick_n(&mut b, 60_000);
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    a.drain_samples(&mut oa);
    b.drain_samples(&mut ob);
    assert_eq!(oa, ob);
    assert!(oa.iter().any(|&s| s.abs() > 100));
}

#[test]
fn save_state_round_trip() {
    let mut a = busy_apu();
    tick_n(&mut a, 12_345);
    let mut out = Vec::new();
    a.drain_samples(&mut out);
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();

    let mut b = Apu::new(44_100);
    let mut r = StateReader::new(&bytes);
    b.load_state(&mut r).unwrap();
    assert!(r.is_finished());

    for apu in [&mut a, &mut b] {
        // DMC fetches are fed identically to both instances.
        for _ in 0..40_000 {
            if apu.dmc_dma_request().is_some() {
                apu.dmc_dma_complete(0x5A);
            }
            apu.tick();
        }
    }
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    a.drain_samples(&mut oa);
    b.drain_samples(&mut ob);
    assert!(!oa.is_empty());
    assert_eq!(oa, ob);
}

#[test]
fn load_state_rejects_other_sample_rate() {
    let a = Apu::new(44_100);
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Apu::new(48_000);
    assert!(b.load_state(&mut StateReader::new(&bytes)).is_err());
}

#[test]
fn reset_clears_channels_and_keeps_frame_mode() {
    let mut apu = busy_apu();
    apu.write(0x4017, 0x80);
    tick_n(&mut apu, 10);
    apu.reset();
    assert_eq!(apu.read_status() & 0x1F, 0);
    tick_n(&mut apu, 100_000);
    assert!(!apu.irq_line(), "five-step mode kept");
}
