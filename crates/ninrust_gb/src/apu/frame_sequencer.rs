//! 512 Hz frame sequencer step counter.

/// Frame sequencer: cycles through steps 0..=7, one per DIV-APU event.
#[derive(Debug, Clone, Default)]
pub(super) struct FrameSequencer {
    /// Step that will run on the next event.
    pub step: u8,
}

impl FrameSequencer {
    /// Returns the step to execute now and advances to the next one.
    pub fn next_step(&mut self) -> u8 {
        let current = self.step & 7;
        self.step = (current + 1) & 7;
        current
    }

    /// Resets the sequencer (power on).
    pub fn reset(&mut self) {
        self.step = 0;
    }
}

/// Whether the step clocks the length counters.
pub(super) fn clocks_length(step: u8) -> bool {
    step & 1 == 0
}

/// Whether the step clocks the frequency sweep.
pub(super) fn clocks_sweep(step: u8) -> bool {
    step == 2 || step == 6
}

/// Whether the step clocks the volume envelopes.
pub(super) fn clocks_envelope(step: u8) -> bool {
    step == 7
}
