//! Final mixer: legacy channels and Direct Sound into one signed 16-bit stereo pair.

/// Everything the mixer needs at one sampling instant.
pub(super) struct MixInput {
    /// Outputs of channels 1..=4 (0..=15 each).
    pub psg: [u8; 4],
    /// Current FIFO A and B samples.
    pub fifo: [i8; 2],
    /// SOUNDCNT_L.
    pub cnt_l: u16,
    /// SOUNDCNT_H.
    pub cnt_h: u16,
    /// SOUNDBIAS.
    pub bias: u16,
}

/// Mixes one stereo frame, returning `(left, right)`.
///
/// Per side: sum of enabled PSG channels times master volume `(0..=7) + 1`, scaled by
/// the 25/50/100% setting, plus each enabled FIFO sample shifted left by 1 (50%) or 2
/// (100%); the bias level is added, the result clamped to 10 bits, centred on 0x200 and
/// scaled by 32 to the i16 range. The bias resolution bits are not modelled.
pub(super) fn mix(m: &MixInput) -> (i16, i16) {
    let side = |s: u32| -> i16 {
        let vol = i32::from((m.cnt_l >> (4 * s)) & 7) + 1;
        let enables = (m.cnt_l >> (8 + 4 * s)) & 15;
        let psg: i32 = (0..4)
            .filter(|i| enables >> i & 1 != 0)
            .map(|i| i32::from(m.psg[i]))
            .sum();
        let psg = match m.cnt_h & 3 {
            0 => (psg * vol) >> 2,
            1 => (psg * vol) >> 1,
            _ => psg * vol,
        };
        let mut total = psg + i32::from(m.bias & 0x3FE);
        for (n, &sample) in m.fifo.iter().enumerate() {
            let en = m.cnt_h >> (8 + 4 * n as u32 + s) & 1 != 0;
            if en {
                let shift = 1 + (m.cnt_h >> (2 + n) & 1);
                total += i32::from(sample) << shift;
            }
        }
        ((total.clamp(0, 0x3FF) - 0x200) << 5) as i16
    };
    (side(1), side(0))
}
