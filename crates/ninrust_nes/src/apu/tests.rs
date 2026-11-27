//! Unit tests for the channel building blocks and register behavior.

use super::Apu;
use super::envelope::Envelope;
use super::noise::Noise;
use super::pulse::Pulse;
use super::sweep::Sweep;
use super::tables::LENGTH_TABLE;
use super::triangle::Triangle;

pub(super) fn tick_n(apu: &mut Apu, n: u32) {
    for _ in 0..n {
        apu.tick();
    }
}

#[test]
fn length_table_values() {
    assert_eq!(LENGTH_TABLE.len(), 32);
    assert_eq!(&LENGTH_TABLE[..4], &[10, 254, 20, 2]);
    assert_eq!(LENGTH_TABLE[31], 30);
    assert_eq!(LENGTH_TABLE[16], 12);
}

#[test]
fn status_reports_length_counters() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4015, 0x0F);
    assert_eq!(apu.read_status(), 0);
    apu.write(0x4003, 0x08);
    assert_eq!(apu.read_status() & 0x0F, 0x01);
    apu.write(0x4007, 0x08);
    apu.write(0x400B, 0x08);
    apu.write(0x400F, 0x08);
    assert_eq!(apu.read_status() & 0x0F, 0x0F);
    apu.write(0x4015, 0x05);
    assert_eq!(apu.read_status() & 0x0F, 0x05);
    apu.write(0x4015, 0x00);
    assert_eq!(apu.read_status() & 0x2F, 0);
    // A disabled channel ignores length loads.
    apu.write(0x4003, 0x08);
    assert_eq!(apu.read_status() & 1, 0);
}

#[test]
fn length_halt_keeps_counter() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4015, 0x03);
    apu.write(0x4000, 0x20); // halt
    apu.write(0x4003, 3 << 3); // length 2
    apu.write(0x4004, 0x00);
    apu.write(0x4007, 3 << 3);
    tick_n(&mut apu, 30_000);
    assert_eq!(apu.read_status() & 3, 0b01);
}

#[test]
fn length_counts_down_on_half_frames() {
    let mut apu = Apu::new(48_000);
    apu.write(0x4015, 0x01);
    apu.write(0x4003, 3 << 3); // length 2
    tick_n(&mut apu, 15_000);
    assert_eq!(apu.read_status() & 1, 1);
    tick_n(&mut apu, 15_000);
    assert_eq!(apu.read_status() & 1, 0);
}

#[test]
fn envelope_decay() {
    let mut env = Envelope::new();
    env.write_control(0x05);
    env.restart();
    env.clock();
    assert_eq!(env.output(), 15);
    for _ in 0..5 {
        env.clock();
        assert_eq!(env.output(), 15);
    }
    env.clock();
    assert_eq!(env.output(), 14);
    for _ in 0..(6 * 20) {
        env.clock();
    }
    assert_eq!(env.output(), 0);
    env.write_control(0x25); // loop
    for _ in 0..6 {
        env.clock();
    }
    assert_eq!(env.output(), 15);
}

#[test]
fn envelope_constant_volume() {
    let mut env = Envelope::new();
    env.write_control(0x17);
    env.restart();
    for _ in 0..40 {
        env.clock();
        assert_eq!(env.output(), 7);
    }
}

#[test]
fn sweep_negate_differs_between_pulses() {
    let mut p1 = Sweep::new(true);
    let mut p2 = Sweep::new(false);
    p1.write(0x89); // enabled, period 0, negate, shift 1
    p2.write(0x89);
    assert_eq!(p1.target(0x100), 0x100 - 0x80 - 1);
    assert_eq!(p2.target(0x100), 0x100 - 0x80);
    let (mut a, mut b) = (0x100u16, 0x100u16);
    p1.clock(&mut a);
    p2.clock(&mut b);
    assert_eq!((a, b), (0x7F, 0x80));
}

#[test]
fn sweep_muting() {
    let up = {
        let mut s = Sweep::new(false);
        s.write(0x00);
        s
    };
    assert!(up.mutes(7));
    assert!(!up.mutes(8));
    assert!(up.mutes(0x7FF)); // target 0xFFE with shift 0
    let mut shifted = Sweep::new(false);
    shifted.write(0x01);
    assert!(!shifted.mutes(0x400)); // 0x400 + 0x200
    assert!(shifted.mutes(0x600)); // 0x600 + 0x300 > 0x7FF
    // Muted channel produces no output even with volume set; audible one does.
    let mut pulse = Pulse::new(false);
    pulse.set_enabled(true);
    pulse.write_register(0, 0xBF);
    pulse.write_register(2, 0x04); // period 4 < 8: muted
    pulse.write_register(3, 0x08);
    for _ in 0..64 {
        pulse.clock_timer();
        assert_eq!(pulse.output(), 0);
    }
    pulse.write_register(2, 0x40);
    let loudest = (0..256)
        .map(|_| {
            pulse.clock_timer();
            pulse.output()
        })
        .max();
    assert_eq!(loudest, Some(15));
}

#[test]
fn triangle_linear_counter_gating() {
    let mut tri = Triangle::new();
    tri.set_enabled(true);
    tri.write_register(0, 0x02); // control clear, reload 2
    tri.write_register(2, 0x02);
    tri.write_register(3, 0x08);
    for _ in 0..30 {
        tri.clock_timer();
    }
    assert_eq!(tri.position(), 0, "linear counter is zero: no advance");
    tri.clock_quarter(); // reload to 2, clears reload flag
    for _ in 0..3 {
        tri.clock_timer();
    }
    assert_eq!(tri.position(), 1);
    tri.clock_quarter();
    tri.clock_quarter(); // counter reaches 0
    let held = tri.position();
    let out = tri.output();
    for _ in 0..30 {
        tri.clock_timer();
    }
    assert_eq!(tri.position(), held);
    assert_eq!(tri.output(), out);
}

#[test]
fn noise_lfsr_sequence_long_mode() {
    let mut n = Noise::new();
    assert_eq!(n.lfsr(), 1);
    n.shift();
    assert_eq!(n.lfsr(), 0x4000);
    n.shift();
    assert_eq!(n.lfsr(), 0x2000);
    n.shift();
    assert_eq!(n.lfsr(), 0x1000);
    let mut steps = 3u32;
    while n.lfsr() != 1 {
        n.shift();
        steps += 1;
    }
    assert_eq!(steps, 32_767);
}

#[test]
fn noise_lfsr_sequence_short_mode() {
    let mut n = Noise::new();
    n.write_register(2, 0x80);
    n.shift();
    assert_eq!(n.lfsr(), 0x4000);
    let mut steps = 1u32;
    while n.lfsr() != 1 {
        n.shift();
        steps += 1;
        assert!(steps < 1000);
    }
    assert!(steps == 93 || steps == 31, "short mode period was {steps}");
}
