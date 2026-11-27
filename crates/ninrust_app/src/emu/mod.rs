//! Emulation thread, commands, pacing, persistence and core factory.

pub mod battery;
pub mod command;
pub mod factory;
pub mod pacing;
pub mod replay_run;
pub mod state_io;
pub mod thread;

pub use command::{EmuCommand, EmuEvent};
pub use factory::{create_system, create_system_with, region_info, test_pattern};
pub use pacing::{FramePacer, PaceAction, audio_needs_frame, target_queue_samples};
pub use thread::{EmuHandle, SharedFrame};
