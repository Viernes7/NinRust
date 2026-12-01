use super::*;

type Aram = Box<[u8; 0x10000]>;

fn aram() -> Aram {
    Box::new([0u8; 0x10000])
}

/// Directory at $0100, sample at $0200 with a looping DC block.
fn setup_dc(dsp: &mut Dsp, ram: &mut Aram, value: u8) {
    ram[0x100] = 0x00;
    ram[0x101] = 0x02;
    ram[0x102] = 0x00;
    ram[0x103] = 0x02;
    ram[0x200] = 0xC3; // range 12, filter 0, loop + end
    for i in 0..8 {
        ram[0x201 + i] = value;
    }
    dsp.write(0x5D, 0x01);
    dsp.write(0x6C, 0x00);
    dsp.write(0x04, 0);
    dsp.write(0x02, 0x00);
    dsp.write(0x03, 0x10);
    dsp.write(0x07, 0x7F); // direct gain
    dsp.write(0x00, 127);
    dsp.write(0x01, 127);
    dsp.write(0x0C, 127);
    dsp.write(0x1C, 127);
}

#[test]
fn silence_flag_mutes_output() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x4C, 1);
    let mut loud = 0;
    for _ in 0..40 {
        loud = loud.max(i32::from(d.sample(&mut ram)[0]).abs());
    }
    assert!(loud > 1000);
    d.write(0x6C, 0x40);
    assert_eq!(d.sample(&mut ram), [0, 0]);
}

#[test]
fn key_on_has_five_sample_delay_and_loop_sets_endx() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x4C, 1);
    for _ in 0..5 {
        assert_eq!(d.sample(&mut ram), [0, 0]);
    }
    for _ in 0..40 {
        d.sample(&mut ram);
    }
    assert_eq!(d.read(0x7C) & 1, 1);
    assert!(d.sample(&mut ram)[0] > 5000);
    d.write(0x7C, 0xFF);
    assert_eq!(d.read(0x7C), 0);
}

#[test]
fn end_without_loop_stops_voice() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    ram[0x200] = 0xC1; // end, no loop
    d.write(0x4C, 1);
    let mut last = 1;
    for _ in 0..80 {
        last = d.sample(&mut ram)[0];
    }
    assert_eq!(last, 0);
    assert_eq!(d.read(0x7C) & 1, 1);
}

#[test]
fn attack_reaches_maximum_in_expected_time() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x05, 0x8F); // ADSR on, attack 15 (+1024 per sample)
    d.write(0x06, 0xE0); // sustain level 7
    d.write(0x4C, 1);
    for _ in 0..5 {
        d.sample(&mut ram);
    }
    d.sample(&mut ram);
    d.sample(&mut ram);
    d.sample(&mut ram);
    assert!(d.read(0x08) >= 0x7E);
    // Slower attack (A = 7 -> rate 15, period 80, +32): ~64 events.
    let mut d = Dsp::new();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x05, 0x87);
    d.write(0x06, 0xE0);
    d.write(0x4C, 1);
    let mut n = 0;
    while d.read(0x08) < 0x7E && n < 20_000 {
        d.sample(&mut ram);
        n += 1;
    }
    assert!((4800..5600).contains(&n), "{n}");
}

#[test]
fn linear_gain_increases_by_steps() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x05, 0x00);
    d.write(0x07, 0xDF); // increase linear, rate 31 (+32 per sample)
    d.write(0x4C, 1);
    for _ in 0..5 {
        d.sample(&mut ram);
    }
    let mut prev = 0;
    for _ in 0..10 {
        d.sample(&mut ram);
        let e = d.read(0x08);
        assert!(e >= prev);
        prev = e;
    }
    assert!(prev >= 10, "{prev}");
}

#[test]
fn key_off_releases_to_silence() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x4C, 1);
    for _ in 0..30 {
        d.sample(&mut ram);
    }
    assert!(d.read(0x08) > 100);
    d.write(0x5C, 1);
    for _ in 0..400 {
        d.sample(&mut ram);
    }
    assert_eq!(d.read(0x08), 0);
}

#[test]
fn noise_is_deterministic_and_nonconstant() {
    let run = || {
        let mut d = Dsp::new();
        let mut ram = aram();
        setup_dc(&mut d, &mut ram, 0x77);
        d.write(0x6C, 0x1F); // fastest noise
        d.write(0x3D, 1);
        d.write(0x4C, 1);
        (0..200).map(|_| d.sample(&mut ram)[0]).collect::<Vec<_>>()
    };
    let a = run();
    assert_eq!(a, run());
    assert!(a[20..].windows(2).any(|w| w[0] != w[1]));
}

#[test]
fn echo_delays_input_by_edl_times_16_ms() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x0C, 0);
    d.write(0x1C, 0);
    d.write(0x2C, 127);
    d.write(0x3C, 127);
    d.write(0x4D, 1); // voice 0 to echo
    d.write(0x7D, 1); // EDL 1 = 512 samples
    d.write(0x6D, 0x80);
    d.write(0x0D, 0);
    d.write(0x7F, 127); // C7 = newest tap
    d.write(0x4C, 1);
    let out: Vec<i16> = (0..560).map(|_| d.sample(&mut ram)[0]).collect();
    assert!(out[..512].iter().all(|&s| s == 0));
    assert!(out[530..540].iter().all(|&s| s > 5000));
}

#[test]
fn echo_write_disabled_keeps_buffer() {
    let mut d = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut d, &mut ram, 0x77);
    d.write(0x4D, 1);
    d.write(0x6C, 0x20);
    d.write(0x6D, 0x80);
    d.write(0x4C, 1);
    for _ in 0..30 {
        d.sample(&mut ram);
    }
    assert!(ram[0x8000..0x8010].iter().all(|&b| b == 0));
}

#[test]
fn state_round_trip_matches() {
    let mut a = Dsp::new();
    let mut ram = aram();
    setup_dc(&mut a, &mut ram, 0x35);
    a.write(0x4C, 1);
    for _ in 0..50 {
        a.sample(&mut ram);
    }
    let mut w = ninrust_core::StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Dsp::new();
    let mut r = ninrust_core::StateReader::new(&bytes);
    assert!(b.load_state(&mut r).is_ok());
    let mut ram2 = ram.clone();
    for _ in 0..100 {
        assert_eq!(a.sample(&mut ram), b.sample(&mut ram2));
    }
}
