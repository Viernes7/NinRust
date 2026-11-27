//! Audio conventions shared by all cores.

/// Number of interleaved channels in audio output (stereo).
pub const AUDIO_CHANNELS: usize = 2;

/// Converts a signed 16-bit sample to a float in `[-1.0, 1.0)`.
pub fn sample_to_f32(s: i16) -> f32 {
    f32::from(s) / 32768.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_range() {
        assert_eq!(sample_to_f32(0), 0.0);
        assert_eq!(sample_to_f32(i16::MIN), -1.0);
        assert!(sample_to_f32(i16::MAX) < 1.0);
    }
}
