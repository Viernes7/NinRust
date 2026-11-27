//! Pure frame pacing helpers. No clock is read here: time is passed in.

use std::time::Duration;

/// Frames of lateness tolerated before the pacer resynchronizes.
const MAX_BEHIND_FRAMES: u32 = 5;
/// Frame rate used when the supplied one is invalid.
const FALLBACK_FRAME_RATE: f64 = 60.0;

/// What the emulation loop should do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceAction {
    /// Run one frame now.
    RunFrame,
    /// Wait this long before asking again.
    Sleep(Duration),
}

/// Clock-driven pacer used when there is no audio device.
#[derive(Debug, Clone)]
pub struct FramePacer {
    period: Duration,
    deadline: Duration,
}

impl FramePacer {
    /// Creates a pacer for `frame_rate` frames per second (invalid -> 60).
    pub fn new(frame_rate: f64) -> Self {
        let rate = if frame_rate.is_finite() && frame_rate > 0.0 {
            frame_rate
        } else {
            FALLBACK_FRAME_RATE
        };
        Self {
            period: Duration::from_secs_f64(1.0 / rate),
            deadline: Duration::ZERO,
        }
    }

    /// Returns the next action given the elapsed time `now`.
    pub fn next_action(&mut self, now: Duration) -> PaceAction {
        if now < self.deadline {
            return PaceAction::Sleep(self.deadline - now);
        }
        if now - self.deadline > self.period * MAX_BEHIND_FRAMES {
            self.deadline = now;
        }
        self.deadline += self.period;
        PaceAction::RunFrame
    }

    /// Restarts pacing from `now` (used after a pause).
    pub fn reset(&mut self, now: Duration) {
        self.deadline = now;
    }
}

/// Returns true when the audio queue is below its target and a frame is due.
pub fn audio_needs_frame(queued_samples: usize, target_samples: usize) -> bool {
    queued_samples < target_samples
}

/// Number of interleaved samples that `latency_ms` of audio occupies.
pub fn target_queue_samples(latency_ms: u32, device_rate: u32, channels: usize) -> usize {
    let frames = u64::from(latency_ms) * u64::from(device_rate) / 1000;
    usize::try_from(frames)
        .unwrap_or(usize::MAX)
        .saturating_mul(channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_then_sleep() {
        let mut p = FramePacer::new(60.0);
        assert_eq!(p.next_action(Duration::ZERO), PaceAction::RunFrame);
        match p.next_action(Duration::ZERO) {
            PaceAction::Sleep(d) => assert!((d.as_secs_f64() * 1000.0 - 16.667).abs() < 0.01),
            other => panic!("expected sleep, got {other:?}"),
        }
    }

    #[test]
    fn deadline_advances_one_period_per_frame() {
        let mut p = FramePacer::new(60.0);
        let period = Duration::from_secs_f64(1.0 / 60.0);
        for i in 0..10 {
            assert_eq!(p.next_action(period * i), PaceAction::RunFrame);
        }
        let PaceAction::Sleep(d) = p.next_action(period * 9) else {
            panic!("expected sleep");
        };
        assert_eq!(d, period);
    }

    #[test]
    fn large_jump_resyncs() {
        let mut p = FramePacer::new(60.0);
        let now = Duration::from_secs(1);
        let mut runs = 0;
        for _ in 0..60 {
            match p.next_action(now) {
                PaceAction::RunFrame => runs += 1,
                PaceAction::Sleep(_) => break,
            }
        }
        assert!(runs <= 3, "ran {runs} frames back to back");
    }

    #[test]
    fn invalid_rate_falls_back_to_60() {
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            let mut p = FramePacer::new(bad);
            p.next_action(Duration::ZERO);
            let PaceAction::Sleep(d) = p.next_action(Duration::ZERO) else {
                panic!("expected sleep");
            };
            assert!((d.as_secs_f64() * 1000.0 - 16.667).abs() < 0.01);
        }
    }

    #[test]
    fn queue_helpers() {
        assert_eq!(target_queue_samples(60, 48000, 2), 5760);
        assert!(audio_needs_frame(10, 20));
        assert!(!audio_needs_frame(20, 20));
    }
}
