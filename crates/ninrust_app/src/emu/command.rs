//! Messages exchanged between the UI thread and the emulation thread.

use std::path::PathBuf;

use ninrust_core::InputState;

/// Command sent from the UI thread to the emulation thread.
#[derive(Debug)]
pub enum EmuCommand {
    /// Replaces the current controller state.
    SetInput(InputState),
    /// Stops running frames until [`EmuCommand::Resume`].
    Pause,
    /// Resumes running frames.
    Resume,
    /// Resets the emulated system.
    Reset,
    /// Writes the current state of the system to `path` (slot shown to the user).
    SaveState {
        /// Slot number 0-9, used only for messages.
        slot: u8,
        /// Destination file.
        path: PathBuf,
    },
    /// Restores the state stored at `path` (slot shown to the user).
    LoadState {
        /// Slot number 0-9, used only for messages.
        slot: u8,
        /// Source file.
        path: PathBuf,
    },
    /// Starts recording a replay that will be written to `path`: the current
    /// state is captured and every following frame's input is stored.
    StartRecording {
        /// Destination `.rpl` file.
        path: PathBuf,
    },
    /// Stops the current recording and writes its file.
    StopRecording,
    /// Loads the replay at `path`, restores its start state and drives the
    /// input from it until its last frame.
    PlayReplay {
        /// Source `.rpl` file.
        path: PathBuf,
    },
    /// Terminates the emulation thread (battery RAM and an active recording
    /// are written first).
    Quit,
}

/// Event sent from the emulation thread back to the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmuEvent {
    /// A recoverable error occurred; the message is human readable.
    Error(String),
    /// A non-error notice for the user (for example an empty slot).
    Notice(String),
    /// The save state of this slot was written.
    StateSaved(u8),
    /// The save state of this slot was restored.
    StateLoaded(u8),
    /// A recording started.
    RecordingStarted,
    /// A recording was written to disk.
    RecordingSaved {
        /// Written file.
        path: PathBuf,
        /// Recorded frames.
        frames: u32,
        /// CRC-32 of the frame after the last recorded frame was emulated.
        frame_crc32: u32,
    },
    /// Playback of a replay started.
    PlaybackStarted {
        /// Frames in the replay.
        frames: u32,
    },
    /// Playback reached the end of the replay (or was interrupted).
    PlaybackFinished {
        /// Frames played.
        frames: u32,
        /// CRC-32 of the last played frame.
        frame_crc32: u32,
    },
}
