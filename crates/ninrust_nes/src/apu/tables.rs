//! Constant lookup tables of the 2A03 / 2A07 APU.

use crate::region::Region;

/// Length counter load values, indexed by the top five bits of $4003/$4007/$400B/$400F.
pub const LENGTH_TABLE: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];

/// Pulse duty sequences: 12.5 %, 25 %, 50 % and negated 25 %.
pub const DUTY_SEQUENCES: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 0, 0, 0],
    [1, 0, 0, 1, 1, 1, 1, 1],
];

/// Triangle 32-step output sequence.
pub const TRIANGLE_SEQUENCE: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];

/// Noise timer periods in CPU cycles (NTSC).
pub const NOISE_PERIODS: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];

/// DMC timer periods in CPU cycles per output bit (NTSC).
pub const DMC_RATES: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
];

/// Noise timer periods in CPU cycles (PAL 2A07).
pub const NOISE_PERIODS_PAL: [u16; 16] = [
    4, 8, 14, 30, 60, 88, 118, 148, 188, 236, 354, 472, 708, 944, 1890, 3778,
];

/// DMC timer periods in CPU cycles per output bit (PAL 2A07).
pub const DMC_RATES_PAL: [u16; 16] = [
    398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
];

/// Noise period table of `region`.
pub fn noise_periods(region: Region) -> &'static [u16; 16] {
    match region {
        Region::Ntsc => &NOISE_PERIODS,
        Region::Pal => &NOISE_PERIODS_PAL,
    }
}

/// DMC rate table of `region`.
pub fn dmc_rates(region: Region) -> &'static [u16; 16] {
    match region {
        Region::Ntsc => &DMC_RATES,
        Region::Pal => &DMC_RATES_PAL,
    }
}

/// Index of `value` in `own`, or failing that in `other` (a state saved in the
/// other region); 0 when it is in neither.
pub fn table_index(own: &[u16; 16], other: &[u16; 16], value: u16) -> usize {
    own.iter()
        .position(|&v| v == value)
        .or_else(|| other.iter().position(|&v| v == value))
        .unwrap_or(0)
}
