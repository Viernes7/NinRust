use super::*;
use ninrust_core::state_format::{StateReader, StateWriter};

fn run(a: &mut Apu, total: u64, out: &mut Vec<i16>) {
    let mut done = 0u64;
    let mut i = 0u64;
    while done < total {
        let c = ((i * 7 + 3) % 13 + 1).min(total - done);
        a.step(c as u32);
        done += c;
        i += 1;
    }
    a.drain_samples(out);
}

#[test]
fn sample_count_exact() {
    let mut a = Apu::new(48_000);
    let mut out = Vec::new();
    run(&mut a, 280_896, &mut out);
    let frames = out.len() / 2;
    assert!(frames == 803 || frames == 804, "{frames}");
    let mut b = Apu::new(48_000);
    let mut out = Vec::new();
    run(&mut b, 280_896 * 60, &mut out);
    let expect = (48_000u64 * 280_896 * 60 + CPU_CLOCK / 2) / CPU_CLOCK;
    assert_eq!(out.len() as u64, expect * 2);
}

#[test]
fn sample_count_independent_of_chunking() {
    let mut a = Apu::new(44_100);
    let mut b = Apu::new(44_100);
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    for _ in 0..100_000 {
        a.step(3);
    }
    b.step(300_000);
    a.drain_samples(&mut oa);
    b.drain_samples(&mut ob);
    assert_eq!(oa.len(), ob.len());
}

#[test]
fn silence_is_bias_centred_zero() {
    let mut a = Apu::new(48_000);
    let mut out = Vec::new();
    a.step(100_000);
    a.drain_samples(&mut out);
    assert!(!out.is_empty() && out.iter().all(|&s| s == 0));
    // A different bias shifts the silent level.
    a.write_io16(0x88, 0x0300);
    a.step(100_000);
    out.clear();
    a.drain_samples(&mut out);
    assert!(out.iter().all(|&s| s == 0x100 << 5));
}

#[test]
fn channel_reaches_mixer() {
    let mut a = Apu::new(48_000);
    a.write_io8(0x84, 0x80);
    a.write_io16(0x80, 0x1177); // ch1 on both sides, max volume
    a.write_io16(0x82, 0x0002); // PSG 100%
    a.write_io8(0x62, 0x80);
    a.write_io8(0x63, 0xF0);
    a.write_io8(0x64, 0x00);
    a.write_io8(0x65, 0x80);
    let mut out = Vec::new();
    a.step(20_000);
    a.drain_samples(&mut out);
    assert!(out.iter().any(|&s| s > 0));
    // Direct Sound at 100% on the left only.
    let mut b = Apu::new(48_000);
    b.write_io8(0x84, 0x80);
    b.write_io16(0x82, 0x0204);
    b.write_io8(0xA0, 0x40);
    b.timer_overflow(0);
    b.step(20_000);
    let mut out = Vec::new();
    b.drain_samples(&mut out);
    assert_eq!(&out[..2], &[(0x40 << 2) << 5, 0]);
}

#[test]
fn state_round_trip_and_rate_check() {
    let mut a = Apu::new(48_000);
    a.write_io8(0x84, 0x80);
    a.write_io16(0x80, 0xFF77);
    a.write_io16(0x82, 0x0B0A);
    a.write_io8(0x60, 0x11);
    a.write_io8(0x63, 0xF3);
    a.write_io8(0x64, 0x40);
    a.write_io8(0x65, 0x85);
    a.write_io8(0x79, 0xF1);
    a.write_io8(0x7C, 0x35);
    a.write_io8(0x7D, 0x80);
    a.write_io8(0x70, 0x80);
    a.write_io8(0x72, 0x00);
    a.write_io8(0x73, 0x20);
    a.write_io8(0x75, 0x84);
    a.write_io32(0xA0, 0x0102_0304);
    a.step(123_457);
    let mut sink = Vec::new();
    a.drain_samples(&mut sink);
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Apu::new(48_000);
    assert!(b.load_state(&mut StateReader::new(&bytes)).is_ok());
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    for apu in [&mut a, &mut b] {
        apu.timer_overflow(0);
        apu.step(200_000);
    }
    a.drain_samples(&mut oa);
    b.drain_samples(&mut ob);
    assert!(!oa.is_empty());
    assert_eq!(oa, ob);
    assert_eq!(a.read_io16(0x84), b.read_io16(0x84));
    let mut c = Apu::new(44_100);
    assert!(c.load_state(&mut StateReader::new(&bytes)).is_err());
}
