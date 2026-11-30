use super::*;

fn run_ticks(p: &mut Psg, n: u32) -> Vec<i32> {
    p.clock(n * 16);
    let mut v = Vec::new();
    p.drain(&mut v);
    v
}

#[test]
fn latch_and_data_write_tone() {
    let mut p = Psg::new();
    p.write(0x8A); // channel 0 tone, low 4 bits = 0xA
    p.write(0x15); // data: high 6 bits = 0x15
    assert_eq!(p.tone[0], (0x15 << 4) | 0xA);
    p.write(0xA3); // channel 1 low
    p.write(0x3F);
    assert_eq!(p.tone[1], (0x3F << 4) | 0x3);
    // Data byte keeps the latch: updates channel 1 again.
    p.write(0x01);
    assert_eq!(p.tone[1], 0x13);
}

#[test]
fn volume_latch_and_data() {
    let mut p = Psg::new();
    p.write(0x90 | 0x05);
    assert_eq!(p.volume[0], 5);
    p.write(0xF0 | 0x02);
    assert_eq!(p.volume[3], 2);
    p.write(0x0C); // data byte with volume latch
    assert_eq!(p.volume[3], 0x0C);
}

#[test]
fn tone_period_toggles_every_n_ticks() {
    let mut p = Psg::new();
    p.write(0x90); // max volume ch0
    p.write(0x85); // period low = 5
    p.write(0x00);
    let s = run_ticks(&mut p, 200);
    // Distinct levels of ch0 change every 5 ticks (stereo pairs).
    let mono: Vec<i32> = s.chunks(2).map(|c| c[0]).collect();
    let mut runs = Vec::new();
    let mut len = 1;
    for i in 1..mono.len() {
        if mono[i] == mono[i - 1] {
            len += 1;
        } else {
            runs.push(len);
            len = 1;
        }
    }
    assert!(runs.len() > 10);
    assert!(runs.iter().skip(1).all(|&r| r == 5), "{runs:?}");
}

#[test]
fn period_zero_or_one_is_constant() {
    let mut p = Psg::new();
    p.write(0x90);
    p.write(0x81); // period 1
    p.write(0x00);
    let s = run_ticks(&mut p, 64);
    assert!(s.iter().all(|&x| x == s[0]));
    assert!(s[0] > 0);
}

#[test]
fn max_attenuation_is_silence() {
    let mut p = Psg::new();
    for v in [0x9F, 0xBF, 0xDF, 0xFF] {
        p.write(v);
    }
    p.write(0x85);
    p.write(0x02);
    let s = run_ticks(&mut p, 500);
    assert!(s.iter().all(|&x| x == 0));
}

#[test]
fn white_noise_lfsr_sequence() {
    let mut p = Psg::new();
    p.write(0xE4); // white noise, rate 0
    assert_eq!(p.lfsr, 0x8000);
    p.shift_lfsr();
    assert_eq!(p.lfsr, 0x4000);
    let mut l: u16 = 0x0009;
    p.lfsr = l;
    p.shift_lfsr();
    let fb = (l & 1) ^ ((l >> 3) & 1);
    l = (l >> 1) | (fb << 15);
    assert_eq!(p.lfsr, l);
    assert_eq!(p.lfsr, 0x0004);
}

#[test]
fn periodic_noise_cycles_in_16_shifts() {
    let mut p = Psg::new();
    p.write(0xE0); // periodic
    let start = p.lfsr;
    for _ in 0..16 {
        p.shift_lfsr();
    }
    assert_eq!(p.lfsr, start);
    p.shift_lfsr();
    assert_eq!(p.lfsr, 0x4000);
}

#[test]
fn noise_rate_follows_selection() {
    let mut p = Psg::new();
    p.write(0xE0);
    let mut shifts = 0;
    let mut last = p.lfsr;
    for _ in 0..1024 {
        p.tick();
        if p.lfsr != last {
            shifts += 1;
            last = p.lfsr;
        }
    }
    // One shift per 32 ticks (N/512 of the Z80 clock).
    assert!((31..=33).contains(&shifts), "{shifts}");
}

#[test]
fn state_roundtrip() {
    let mut p = Psg::new();
    for v in [0x8A, 0x15, 0x90, 0xE5, 0xB2] {
        p.write(v);
    }
    p.clock(1000);
    let mut w = StateWriter::new();
    p.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut q = Psg::new();
    let mut r = StateReader::new(&bytes);
    q.load_state(&mut r).unwrap();
    p.samples.clear();
    assert_eq!(p, q);
    p.clock(777);
    q.clock(777);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    p.drain(&mut a);
    q.drain(&mut b);
    assert_eq!(a, b);
}
