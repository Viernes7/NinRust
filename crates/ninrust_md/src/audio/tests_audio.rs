use super::*;

const NTSC: u32 = 53_693_175;
const PAL: u32 = 53_203_424;

fn frame(mixer: &mut AudioMixer, lines: u32, value: i32) -> usize {
    let ym = lines * 3420 / 1008;
    let psg = lines * 3420 / 240;
    mixer.push_ym(&vec![value; ym as usize * 2]);
    mixer.push_psg(&vec![value; psg as usize * 2]);
    let mut out = Vec::new();
    mixer.drain(&mut out);
    out.len() / 2
}

#[test]
fn ntsc_frame_sample_count() {
    let mut m = AudioMixer::new(NTSC, 48_000);
    let total: usize = (0..60).map(|_| frame(&mut m, 262, 1000)).sum();
    let per = total / 60;
    assert!((795..=805).contains(&per), "{per}");
}

#[test]
fn pal_frame_sample_count() {
    let mut m = AudioMixer::new(PAL, 48_000);
    let total: usize = (0..50).map(|_| frame(&mut m, 313, 1000)).sum();
    let per = total / 50;
    assert!((955..=970).contains(&per), "{per}");
}

#[test]
fn silence_in_silence_out() {
    let mut m = AudioMixer::new(NTSC, 48_000);
    let mut out = Vec::new();
    m.push_ym(&vec![0; 2000]);
    m.push_psg(&vec![0; 8000]);
    m.drain(&mut out);
    assert!(!out.is_empty());
    assert!(out.iter().all(|&s| s == 0));
}

#[test]
fn saturates_instead_of_wrapping() {
    let mut m = AudioMixer::new(NTSC, 48_000);
    let mut out = Vec::new();
    for _ in 0..20 {
        m.push_ym(&vec![1_000_000; 1800]);
        m.push_psg(&vec![1_000_000; 7000]);
        m.drain(&mut out);
    }
    assert_eq!(*out.last().unwrap(), i16::MAX);
    let mut m = AudioMixer::new(NTSC, 48_000);
    let mut out = Vec::new();
    for _ in 0..20 {
        m.push_ym(&vec![-1_000_000; 1800]);
        m.push_psg(&vec![-1_000_000; 7000]);
        m.drain(&mut out);
    }
    assert_eq!(*out.last().unwrap(), i16::MIN);
}

#[test]
fn constant_input_converges() {
    let mut m = AudioMixer::new(NTSC, 48_000);
    let mut out = Vec::new();
    for _ in 0..10 {
        frame(&mut m, 262, 4000);
    }
    m.push_ym(&vec![4000; 1000]);
    m.push_psg(&vec![0; 4000]);
    m.drain(&mut out);
    assert!((out[out.len() - 1] as i32 - 4000).abs() < 100);
}

#[test]
fn deterministic_and_reset() {
    let run = || {
        let mut m = AudioMixer::new(NTSC, 48_000);
        let mut out = Vec::new();
        for i in 0..5 {
            m.push_ym(&(0..1800).map(|x| (x * 37 + i) % 5000).collect::<Vec<_>>());
            m.push_psg(&(0..7000).map(|x| (x * 11) % 3000).collect::<Vec<_>>());
            m.drain(&mut out);
        }
        out
    };
    assert_eq!(run(), run());
    let mut m = AudioMixer::new(NTSC, 48_000);
    m.push_ym(&[1, 1, 2, 2]);
    m.reset();
    let mut out = Vec::new();
    m.drain(&mut out);
    assert!(out.is_empty());
}
