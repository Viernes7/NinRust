//! APU unit tests.

use ninrust_core::{StateReader, StateWriter};

use super::Apu;

fn collect(apu: &mut Apu) -> Vec<i16> {
    let mut v = Vec::new();
    apu.drain_samples(&mut v);
    v
}

fn fresh() -> Apu {
    // Power cycle: all registers zero, no channel active.
    let mut apu = Apu::new(48_000);
    apu.write(0xFF26, 0x00);
    apu.write(0xFF26, 0x80);
    apu
}

#[test]
fn read_masks() {
    let masks: [u8; 0x16] = [
        0x80, 0x3F, 0x00, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF, 0xBF,
        0xFF, 0xFF, 0x00, 0x00, 0xBF, 0x00, 0x00,
    ];
    let mut apu = Apu::new(48_000);
    for (i, mask) in masks.iter().enumerate() {
        for v in [0x00u8, 0xFF] {
            let addr = 0xFF10 + i as u16;
            apu.write(addr, v);
            let expected = if matches!(i, 5 | 0x0F) {
                0xFF
            } else {
                v | mask
            };
            assert_eq!(apu.read(addr), expected, "addr {addr:#06X} value {v:#04X}");
        }
    }
    assert_eq!(apu.read(0xFF26) & 0xF0, 0xF0);
    for addr in 0xFF27..=0xFF2F {
        assert_eq!(apu.read(addr), 0xFF);
    }
}

#[test]
fn power_off_clears_and_ignores_writes() {
    let mut apu = Apu::new(48_000);
    apu.write(0xFF30, 0xAB);
    apu.write(0xFF24, 0x77);
    apu.write(0xFF17, 0xF0);
    apu.write(0xFF26, 0x00);
    assert_eq!(apu.read(0xFF26), 0x70);
    assert_eq!(apu.read(0xFF24), 0x00);
    assert_eq!(apu.read(0xFF17), 0x00);
    apu.write(0xFF24, 0x77);
    assert_eq!(apu.read(0xFF24), 0x00);
    assert_eq!(apu.read(0xFF30), 0xAB);
    apu.write(0xFF31, 0xCD);
    assert_eq!(apu.read(0xFF31), 0xCD);
    // Length writes still work while off.
    apu.write(0xFF16, 0x3E);
    assert_eq!(apu.ch2.length.counter, 2);
}

#[test]
fn sample_counts_are_exact() {
    for (rate, frames) in [(48_000u32, 48_000usize), (44_100, 44_100)] {
        let mut apu = Apu::new(rate);
        for _ in 0..1_048_576 {
            apu.tick();
        }
        assert_eq!(collect(&mut apu).len(), frames * 2);
    }
}

#[test]
fn silence_when_idle() {
    let mut apu = fresh();
    for _ in 0..100_000 {
        apu.tick();
    }
    assert!(collect(&mut apu).iter().all(|&s| s == 0));
    // Post-boot state settles to zero once the high-pass removes the DC level.
    let mut boot = Apu::new(48_000);
    for _ in 0..1_048_576 {
        boot.tick();
    }
    let s = collect(&mut boot);
    assert!(s[s.len() - 1000..].iter().all(|&x| x == 0));
}

#[test]
fn square_ch2_frequency() {
    let mut apu = fresh();
    apu.write(0xFF24, 0x77);
    apu.write(0xFF25, 0xFF);
    apu.write(0xFF16, 0x80);
    apu.write(0xFF17, 0xF0);
    apu.write(0xFF18, (1750 & 0xFF) as u8);
    apu.write(0xFF19, 0x80 | (1750 >> 8) as u8);
    for _ in 0..1_048_576 {
        apu.tick();
    }
    let samples = collect(&mut apu);
    assert!(samples.iter().any(|&s| s != 0));
    let mut crossings = 0u32;
    let mut last = 0i16;
    for s in samples.iter().step_by(2).copied().filter(|&s| s != 0) {
        if last != 0 && (s > 0) != (last > 0) {
            crossings += 1;
        }
        last = s;
    }
    let expected = 2.0 * 4_194_304.0 / (298.0 * 4.0 * 8.0);
    let ratio = f64::from(crossings) / expected;
    assert!((0.95..=1.05).contains(&ratio), "crossings {crossings}");
}

#[test]
fn length_expires_channel() {
    let mut apu = fresh();
    apu.write(0xFF16, 63);
    apu.write(0xFF17, 0xF0);
    apu.write(0xFF19, 0xC0);
    assert_eq!(apu.read(0xFF26) & 0x02, 0x02);
    apu.div_event();
    assert_eq!(apu.read(0xFF26) & 0x02, 0x00);
}

#[test]
fn sweep_overflow_disables_ch1() {
    let mut apu = fresh();
    apu.write(0xFF10, 0x11);
    apu.write(0xFF12, 0xF0);
    apu.write(0xFF13, 0x00);
    apu.write(0xFF14, 0x84); // freq 0x400
    apu.div_event();
    apu.div_event();
    assert_eq!(apu.read(0xFF26) & 1, 1);
    apu.div_event(); // step 2: sweep
    assert_eq!(apu.read(0xFF26) & 1, 0);
    // Overflow check on trigger.
    apu.write(0xFF14, 0x87);
    assert_eq!(apu.read(0xFF26) & 1, 0);
}

#[test]
fn envelope_steps_on_step_7() {
    let mut apu = fresh();
    apu.write(0xFF17, 0xF1);
    apu.write(0xFF19, 0x80);
    for _ in 0..7 {
        apu.div_event();
    }
    assert_eq!(apu.ch2.envelope.volume, 15);
    apu.div_event();
    assert_eq!(apu.ch2.envelope.volume, 14);
    for _ in 0..8 {
        apu.div_event();
    }
    assert_eq!(apu.ch2.envelope.volume, 13);
}

#[test]
fn noise_lfsr_matches_reference() {
    let mut apu = fresh();
    apu.write(0xFF21, 0xF0);
    apu.write(0xFF23, 0x80);
    let mut reference: u16 = 0x7FFF;
    for _ in 0..20 {
        apu.ch4.step_lfsr();
        let bit = (reference & 1) ^ ((reference >> 1) & 1);
        reference = (reference >> 1) | (bit << 14);
        assert_eq!(apu.ch4.lfsr, reference);
    }
    apu.write(0xFF22, 0x08);
    apu.write(0xFF23, 0x80);
    // Warm up so the upper bits are fed by the 7-bit feedback only.
    for _ in 0..15 {
        apu.ch4.step_lfsr();
    }
    let start = apu.ch4.lfsr;
    let mut period = 0;
    loop {
        apu.ch4.step_lfsr();
        period += 1;
        if apu.ch4.lfsr == start || period > 1000 {
            break;
        }
    }
    assert_eq!(period, 127);
}

#[test]
fn wave_volume_codes_and_ram() {
    let mut apu = fresh();
    for i in 0..16u16 {
        apu.write(0xFF30 + i, 0xFF);
        assert_eq!(apu.read(0xFF30 + i), 0xFF);
    }
    apu.write(0xFF1A, 0x80);
    for (code, expected) in [(0u8, 0u8), (1, 15), (2, 7), (3, 3)] {
        apu.write(0xFF1C, code << 5);
        apu.write(0xFF1E, 0x80);
        assert_eq!(apu.read(0xFF26) & 4, 4);
        assert_eq!(apu.ch3.output(), expected, "code {code}");
    }
    apu.write(0xFF1A, 0x00);
    assert_eq!(apu.read(0xFF26) & 4, 0);
}

#[test]
fn save_load_round_trip() {
    let mut a = fresh();
    a.write(0xFF24, 0x77);
    a.write(0xFF25, 0xFF);
    a.write(0xFF10, 0x11);
    a.write(0xFF12, 0xF2);
    a.write(0xFF13, 0x80);
    a.write(0xFF14, 0x83);
    a.write(0xFF17, 0xA1);
    a.write(0xFF18, 0x40);
    a.write(0xFF19, 0x85);
    a.write(0xFF21, 0xF1);
    a.write(0xFF22, 0x35);
    a.write(0xFF23, 0x80);
    a.write(0xFF30, 0x12);
    a.write(0xFF1A, 0x80);
    a.write(0xFF1C, 0x20);
    a.write(0xFF1E, 0x82);
    for i in 0..30_000u32 {
        a.tick();
        if i % 2000 == 0 {
            a.div_event();
        }
    }
    collect(&mut a);
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Apu::new(48_000);
    let mut r = StateReader::new(&bytes);
    b.load_state(&mut r).unwrap();
    for i in 0..60_000u32 {
        a.tick();
        b.tick();
        if i % 1500 == 0 {
            a.div_event();
            b.div_event();
        }
    }
    let (sa, sb) = (collect(&mut a), collect(&mut b));
    assert!(!sa.is_empty());
    assert_eq!(sa, sb);
}
