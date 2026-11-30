use ninrust_core::state_format::{StateReader, StateWriter};

use super::*;

fn reg(chip: &mut Ym2612, r: u8, v: u8) {
    chip.write(0, r);
    chip.write(1, v);
}

/// Channel 1, algorithm 7, only operator 4 audible (TL 0, AR 31, no decay).
fn setup_tone(chip: &mut Ym2612, fnum: u16, block: u8, pan: u8) {
    for slot in 0..4u8 {
        let off = slot * 4;
        reg(chip, 0x30 + off, 0x01);
        reg(chip, 0x40 + off, if slot == 3 { 0 } else { 127 });
        reg(chip, 0x50 + off, 0x1F);
        reg(chip, 0x60 + off, 0);
        reg(chip, 0x70 + off, 0);
        reg(chip, 0x80 + off, 0x0F);
    }
    reg(chip, 0xB0, 0x07);
    reg(chip, 0xB4, pan);
    reg(chip, 0xA4, (block << 3) | (fnum >> 8) as u8);
    reg(chip, 0xA0, fnum as u8);
}

fn render(chip: &mut Ym2612, samples: u32) -> Vec<i32> {
    chip.clock(samples * CYCLES_PER_SAMPLE);
    let mut v = Vec::new();
    chip.drain(&mut v);
    v
}

fn left(v: &[i32]) -> Vec<i32> {
    v.iter().step_by(2).copied().collect()
}

fn crossings(s: &[i32]) -> Vec<usize> {
    (1..s.len())
        .filter(|&i| s[i - 1] <= 0 && s[i] > 0)
        .collect()
}

#[test]
fn pure_sine_has_expected_period() {
    let mut chip = Ym2612::new();
    // inc = (1024 << 4) >> 1 = 8192, period = 2^20 / 8192 = 128 samples.
    setup_tone(&mut chip, 1024, 4, 0xC0);
    reg(&mut chip, 0x28, 0xF0);
    let s = left(&render(&mut chip, 1000));
    let c = crossings(&s);
    assert!(c.len() > 5);
    // The first crossing is skewed by the attack delay; the rest are exact.
    for w in c[1..].windows(2) {
        assert_eq!(w[1] - w[0], 128);
    }
    assert!(s.iter().copied().max().unwrap_or(0) > 6000);
}

#[test]
fn envelope_follows_key_on_and_key_off() {
    let mut chip = Ym2612::new();
    setup_tone(&mut chip, 1024, 4, 0xC0);
    reg(&mut chip, 0x60 + 12, 31); // op 4 D1R fast
    reg(&mut chip, 0x80 + 12, 0xFF); // SL 15, RR 15
    assert_eq!(chip.channels[0].ops[3].env, 1023);
    reg(&mut chip, 0x28, 0xF0);
    render(&mut chip, 3);
    assert_eq!(chip.channels[0].ops[3].env, 0);
    assert_eq!(chip.channels[0].ops[3].state, operator::EgState::Decay1);
    render(&mut chip, 900);
    assert!(chip.channels[0].ops[3].env > 0x200);
    reg(&mut chip, 0x60 + 12, 0);
    reg(&mut chip, 0x28, 0x00);
    assert_eq!(chip.channels[0].ops[3].state, operator::EgState::Release);
    render(&mut chip, 3000);
    assert_eq!(chip.channels[0].ops[3].env, 1023);
    let s = render(&mut chip, 300);
    assert!(s.iter().all(|&x| x == 0));
}

#[test]
fn dac_replaces_channel_six() {
    let mut chip = Ym2612::new();
    reg(&mut chip, 0x2B, 0x80);
    reg(&mut chip, 0x2A, 0xC0);
    let s = render(&mut chip, 4);
    assert_eq!(s.len(), 8);
    assert!(s.iter().all(|&x| x == (0x40 << 6)));
    reg(&mut chip, 0x2A, 0x40);
    let s = render(&mut chip, 1);
    assert_eq!(s, vec![-(0x40 << 6), -(0x40 << 6)]);
}

#[test]
fn panning_selects_output_side() {
    let mut chip = Ym2612::new();
    setup_tone(&mut chip, 1024, 4, 0x80);
    reg(&mut chip, 0x28, 0xF0);
    let s = render(&mut chip, 200);
    assert!(s.iter().step_by(2).any(|&x| x != 0));
    assert!(s.iter().skip(1).step_by(2).all(|&x| x == 0));
    reg(&mut chip, 0xB4, 0x40);
    let s = render(&mut chip, 200);
    assert!(s.iter().step_by(2).all(|&x| x == 0));
    assert!(s.iter().skip(1).step_by(2).any(|&x| x != 0));
    reg(&mut chip, 0xB4, 0x00);
    let s = render(&mut chip, 200);
    assert!(s.iter().all(|&x| x == 0));
}

fn peaks(s: &[i32]) -> Vec<i32> {
    s.chunks(128)
        .map(|c| c.iter().map(|x| x.abs()).max().unwrap_or(0))
        .collect()
}

#[test]
fn lfo_modulates_amplitude_with_ams() {
    let mut flat = Ym2612::new();
    setup_tone(&mut flat, 1024, 4, 0xC0);
    reg(&mut flat, 0x22, 0x0F);
    reg(&mut flat, 0x60 + 12, 0x80); // AM enabled on op 4
    reg(&mut flat, 0x28, 0xF0);
    let p = peaks(&left(&render(&mut flat, 2560)));
    let (lo, hi) = (
        p.iter().min().copied().unwrap_or(0),
        p.iter().max().copied().unwrap_or(0),
    );
    assert!(hi - lo <= 40, "AMS 0 must stay flat: {lo}..{hi}");

    let mut chip = Ym2612::new();
    setup_tone(&mut chip, 1024, 4, 0xF0); // AMS 3
    reg(&mut chip, 0x22, 0x0F);
    reg(&mut chip, 0x60 + 12, 0x80);
    reg(&mut chip, 0x28, 0xF0);
    let p = peaks(&left(&render(&mut chip, 2560)));
    let (lo, hi) = (
        p.iter().min().copied().unwrap_or(0),
        p.iter().max().copied().unwrap_or(0),
    );
    assert!(hi - lo > 1000, "AMS 3 must vary: {lo}..{hi}");
}

#[test]
fn channel_three_special_mode_uses_per_operator_frequency() {
    let mut chip = Ym2612::new();
    // Channel 3 (index 2): only S1 audible.
    for slot in 0..4u8 {
        let off = slot * 4 + 2;
        reg(&mut chip, 0x30 + off, 0x01);
        reg(&mut chip, 0x40 + off, if slot == 0 { 0 } else { 127 });
        reg(&mut chip, 0x50 + off, 0x1F);
        reg(&mut chip, 0x80 + off, 0x0F);
    }
    reg(&mut chip, 0xB2, 0x07);
    reg(&mut chip, 0xA6, (4 << 3) | 4); // fnum 1024, block 4 -> 128 samples
    reg(&mut chip, 0xA2, 0);
    reg(&mut chip, 0x28, 0xF2);
    let c = crossings(&left(&render(&mut chip, 800)));
    assert_eq!(c[2] - c[1], 128);
    // Special mode: S1 gets fnum 1024, block 5 -> 64 samples.
    reg(&mut chip, 0x27, 0x40);
    reg(&mut chip, 0xAD, (5 << 3) | 4);
    reg(&mut chip, 0xA9, 0);
    let c = crossings(&left(&render(&mut chip, 800)));
    assert_eq!(c[c.len() - 1] - c[c.len() - 2], 64);
}

fn busy_song(chip: &mut Ym2612) -> Vec<i32> {
    setup_tone(chip, 900, 3, 0xC0);
    reg(chip, 0x22, 0x0C);
    reg(chip, 0xB4, 0xC5);
    reg(chip, 0x28, 0xF0);
    render(chip, 700)
}

#[test]
fn save_state_round_trip_continues_identically() {
    let mut a = Ym2612::new();
    busy_song(&mut a);
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Ym2612::new();
    let mut r = StateReader::new(&bytes);
    assert!(b.load_state(&mut r).is_ok());
    assert!(r.is_finished());
    assert_eq!(render(&mut a, 500), render(&mut b, 500));
    assert!(b.load_state(&mut StateReader::new(&bytes[..10])).is_err());
}

#[test]
fn two_runs_are_identical() {
    let (mut a, mut b) = (Ym2612::new(), Ym2612::new());
    let (sa, sb) = (busy_song(&mut a), busy_song(&mut b));
    assert_eq!(sa, sb);
    assert!(sa.iter().any(|&x| x != 0));
}

#[test]
fn ssg_eg_loops_envelope() {
    let mut chip = Ym2612::new();
    setup_tone(&mut chip, 1024, 4, 0xC0);
    reg(&mut chip, 0x90 + 12, 0x08); // SSG-EG loop
    reg(&mut chip, 0x60 + 12, 31);
    reg(&mut chip, 0x80 + 12, 0xF0);
    reg(&mut chip, 0x28, 0xF0);
    let mut restarts = 0;
    let mut prev = 0;
    for _ in 0..300 {
        render(&mut chip, 3);
        let env = chip.channels[0].ops[3].env;
        assert!(env <= 0x240);
        if env < prev {
            restarts += 1;
        }
        prev = env;
    }
    assert!(
        restarts >= 5,
        "SSG-EG loop must restart the envelope: {restarts}"
    );
}
