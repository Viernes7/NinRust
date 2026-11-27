//! Messages exchanged between the UI thread and the emulation thread.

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
    /// Terminates the emulation thread.
    Quit,
}

/// Event sent from the emulation thread back to the UI thread.
#[derive(Debug, Clone)]
pub enum EmuEvent {
    /// A recoverable error occurred; the message is human readable.
    Error(String),
}
