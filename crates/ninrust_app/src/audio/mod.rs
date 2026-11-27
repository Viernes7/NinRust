//! Audio output (cpal), ring buffer and resampling.

pub mod control;
pub mod output;
pub mod resampler;

pub use control::AudioControl;
pub use output::{AudioOutput, AudioSink, open};
pub use resampler::Resampler;

/// Error text used when no audio device exists.
pub const NO_DEVICE: &str = "No audio output device was found.";
/// Error text used when the device has no f32 output format.
pub const NO_F32_FORMAT: &str = "The audio device does not support f32 output.";
