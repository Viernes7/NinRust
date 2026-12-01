//! ADSR / GAIN envelopes and the shared rate counter.

/// Envelope phases.
pub(crate) const ATTACK: u8 = 0;
pub(crate) const DECAY: u8 = 1;
pub(crate) const SUSTAIN: u8 = 2;
pub(crate) const RELEASE: u8 = 3;

/// Period (in samples) of each of the 32 rates; rate 0 never fires.
pub(crate) const RATE_PERIOD: [u32; 32] = [
    0, 2048, 1536, 1280, 1024, 768, 640, 512, 384, 320, 256, 192, 160, 128, 96, 80, 64, 48, 40, 32,
    24, 20, 16, 12, 10, 8, 6, 5, 4, 3, 2, 1,
];

fn rate_offset(rate: usize) -> u32 {
    match rate {
        1..=29 => [0, 1040, 536][(rate - 1) % 3],
        _ => 0,
    }
}

/// Advances the global counter by one sample (counts down, wraps at 0).
pub(crate) fn tick_counter(counter: u16) -> u16 {
    if counter == 0 { 0x77FF } else { counter - 1 }
}

/// True when `rate` fires on this counter value.
pub(crate) fn rate_hit(counter: u16, rate: usize) -> bool {
    let rate = rate & 31;
    rate != 0 && (u32::from(counter) + rate_offset(rate)) % RATE_PERIOD[rate] == 0
}

fn exp_decrease(env: &mut i32) {
    *env -= 1;
    *env -= *env >> 8;
}

/// Runs one envelope step for a voice.
pub(crate) fn step(env: &mut i32, mode: &mut u8, adsr1: u8, adsr2: u8, gain: u8, counter: u16) {
    if *mode == RELEASE {
        *env = (*env - 8).max(0);
        return;
    }
    if adsr1 & 0x80 != 0 {
        match *mode {
            ATTACK => {
                let rate = usize::from(adsr1 & 15) * 2 + 1;
                if rate_hit(counter, rate) {
                    *env += if rate == 31 { 1024 } else { 32 };
                }
            }
            DECAY => {
                if rate_hit(counter, usize::from((adsr1 >> 4) & 7) * 2 + 16) {
                    exp_decrease(env);
                }
            }
            _ => {
                if rate_hit(counter, usize::from(adsr2 & 31)) {
                    exp_decrease(env);
                }
            }
        }
        *env = (*env).clamp(0, 0x7FF);
        if *mode == ATTACK && *env >= 0x7E0 {
            *mode = DECAY;
        }
        if *mode == DECAY && (*env >> 8) <= i32::from(adsr2 >> 5) {
            *mode = SUSTAIN;
        }
    } else if gain & 0x80 == 0 {
        *env = i32::from(gain & 0x7F) * 16;
    } else {
        if rate_hit(counter, usize::from(gain & 31)) {
            match (gain >> 5) & 3 {
                0 => *env -= 32,
                1 => exp_decrease(env),
                2 => *env += 32,
                _ => *env += if *env < 0x600 { 32 } else { 8 },
            }
        }
        *env = (*env).clamp(0, 0x7FF);
    }
}
