//! Shared contracts and types for NinRust emulation cores.
//!
//! This crate is pure: no I/O, no threads and no wall clock. It defines the
//! contract between the desktop frontend and every emulation core.

pub mod audio;
pub mod crc32;
pub mod error;
pub mod input;
pub mod region;
pub mod replay;
pub mod rom_info;
pub mod state_format;
pub mod system;
pub mod test_pattern;
pub mod video;

pub use audio::{AUDIO_CHANNELS, sample_to_f32};
pub use crc32::{Crc32Hasher, crc32};
pub use error::{CoreError, CoreResult};
pub use input::{Button, InputState, MAX_PLAYERS, PointerState};
pub use region::Region;
pub use replay::{MAX_REPLAY_FRAMES, REPLAY_MAGIC, REPLAY_VERSION, Replay};
pub use rom_info::{MAX_ROM_SIZE, RomImage};
pub use state_format::{
    STATE_HEADER_LEN, STATE_MAGIC, StateHeader, StateReader, StateWriter, decode_state,
    encode_state,
};
pub use system::{System, SystemInfo, SystemKind};
pub use test_pattern::TestPatternSystem;
pub use video::FrameBuffer;
