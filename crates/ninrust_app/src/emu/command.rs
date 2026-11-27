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
    /// Terminates the emulation thread (battery RAM is flushed first).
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
}
