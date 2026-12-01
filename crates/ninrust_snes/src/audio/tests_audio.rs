use super::*;

#[test]
fn rate_ratio_is_respected() {
    let mut r = Resampler::new(32_000, 48_000);
    for i in 0..32_000 {
        r.push([(i % 100) as i16, 0]);
    }
    let mut out = Vec::new();
    r.drain(&mut out);
    let frames = (out.len() / 2) as i64;
    assert!((frames - 48_000).abs() <= 1, "{frames}");
}

#[test]
fn constant_wave_stays_constant() {
    let mut r = Resampler::new(32_000, 48_000);
    for _ in 0..500 {
        r.push([1234, -4321]);
    }
    let mut out = Vec::new();
    r.drain(&mut out);
    assert!(out.chunks(2).all(|f| f[0] == 1234 && f[1] == -4321));
}

#[test]
fn state_round_trip() {
    let mut a = Resampler::new(32_000, 48_000);
    for i in 0..37 {
        a.push([i, -i]);
    }
    let mut w = StateWriter::new();
    a.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut b = Resampler::new(1, 1);
    let mut rd = StateReader::new(&bytes);
    assert!(b.load_state(&mut rd).is_ok());
    let (mut oa, mut ob) = (Vec::new(), Vec::new());
    a.drain(&mut oa);
    oa.clear();
    for i in 0..50 {
        a.push([i, 7]);
        b.push([i, 7]);
    }
    a.drain(&mut oa);
    b.drain(&mut ob);
    assert_eq!(oa, ob);
}
