//! Volume and mute settings shared between the UI and the audio callback.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Lock-free volume/mute state; clones share the same values.
#[derive(Clone, Debug)]
pub struct AudioControl {
    volume: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
}

impl AudioControl {
    /// Creates a control with the given volume (clamped to 0..=1) and mute flag.
    pub fn new(volume: f32, muted: bool) -> Self {
        let control = Self {
            volume: Arc::new(AtomicU32::new(0)),
            muted: Arc::new(AtomicBool::new(muted)),
        };
        control.set_volume(volume);
        control
    }

    /// Sets the volume, clamped to 0..=1 (NaN becomes 0).
    pub fn set_volume(&self, volume: f32) {
        let v = if volume.is_nan() {
            0.0
        } else {
            volume.clamp(0.0, 1.0)
        };
        self.volume.store(v.to_bits(), Ordering::Relaxed);
    }

    /// Returns the current volume in 0..=1.
    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    /// Mutes or unmutes the output.
    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    /// Returns whether the output is muted.
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    /// Gain to apply to samples: 0 when muted, else the volume.
    pub fn gain(&self) -> f32 {
        if self.is_muted() { 0.0 } else { self.volume() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_is_clamped() {
        let c = AudioControl::new(2.0, false);
        assert_eq!(c.volume(), 1.0);
        c.set_volume(-1.0);
        assert_eq!(c.volume(), 0.0);
        c.set_volume(0.5);
        assert_eq!(c.gain(), 0.5);
    }

    #[test]
    fn mute_zeroes_gain_and_clones_share() {
        let c = AudioControl::new(0.8, false);
        let d = c.clone();
        d.set_muted(true);
        assert!(c.is_muted());
        assert_eq!(c.gain(), 0.0);
        assert_eq!(c.volume(), 0.8);
    }
}
