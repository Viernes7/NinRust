//! Global keyboard shortcuts.

use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers};

/// An action triggered from the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    /// Open the ROM dialog.
    OpenRom,
    /// Pause or resume.
    TogglePause,
    /// Reset the system.
    Reset,
    /// Enter or leave fullscreen.
    ToggleFullscreen,
    /// Mute or unmute.
    ToggleMute,
    /// Leave fullscreen (Escape).
    ExitFullscreen,
    /// Save the active state slot.
    SaveState,
    /// Load the active state slot.
    LoadState,
    /// Select the previous slot.
    PrevSlot,
    /// Select the next slot.
    NextSlot,
    /// Start or stop recording a replay.
    ToggleRecording,
}

/// Shortcut of "Open ROM".
pub const OPEN_ROM: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
/// Shortcut of "Pause"/"Resume".
pub const PAUSE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::P);
/// Shortcut of "Reset".
pub const RESET: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::R);
/// Shortcut of "Fullscreen".
pub const FULLSCREEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F11);
/// Shortcut of "Mute".
pub const MUTE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::M);
/// Escape, only active in fullscreen.
pub const ESCAPE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Escape);

/// Shortcut of "Save state".
pub const SAVE_STATE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
/// Shortcut of "Previous slot".
pub const PREV_SLOT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F6);
/// Shortcut of "Next slot".
pub const NEXT_SLOT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F7);
/// Shortcut of "Load state".
pub const LOAD_STATE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F8);

/// Shortcut of "Start/Stop recording".
pub const RECORD: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F2);

/// Every binding.
pub const TABLE: [(UiAction, KeyboardShortcut); 11] = [
    (UiAction::OpenRom, OPEN_ROM),
    (UiAction::TogglePause, PAUSE),
    (UiAction::Reset, RESET),
    (UiAction::ToggleFullscreen, FULLSCREEN),
    (UiAction::ToggleMute, MUTE),
    (UiAction::ExitFullscreen, ESCAPE),
    (UiAction::SaveState, SAVE_STATE),
    (UiAction::LoadState, LOAD_STATE),
    (UiAction::PrevSlot, PREV_SLOT),
    (UiAction::NextSlot, NEXT_SLOT),
    (UiAction::ToggleRecording, RECORD),
];

/// Consumes the pressed shortcuts. Nothing is consumed while `blocked`
/// (key capture) or while a text field wants the keyboard.
pub fn poll(ctx: &Context, fullscreen: bool, blocked: bool) -> Vec<UiAction> {
    if blocked || ctx.wants_keyboard_input() {
        return Vec::new();
    }
    ctx.input_mut(|input| {
        TABLE
            .iter()
            .filter(|(action, _)| *action != UiAction::ExitFullscreen || fullscreen)
            .filter(|(_, shortcut)| input.consume_shortcut(shortcut))
            .map(|(action, _)| *action)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_duplicate_combos() {
        for (i, (_, a)) in TABLE.iter().enumerate() {
            for (_, b) in TABLE.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn f2_toggles_recording() {
        let found = TABLE.iter().find(|(_, s)| s.logical_key == Key::F2);
        assert_eq!(found.map(|(a, _)| *a), Some(UiAction::ToggleRecording));
    }

    #[test]
    fn state_keys_map_to_actions() {
        let find = |key| {
            TABLE
                .iter()
                .find(|(_, s)| s.logical_key == key)
                .map(|(a, _)| *a)
        };
        assert_eq!(find(Key::F5), Some(UiAction::SaveState));
        assert_eq!(find(Key::F6), Some(UiAction::PrevSlot));
        assert_eq!(find(Key::F7), Some(UiAction::NextSlot));
        assert_eq!(find(Key::F8), Some(UiAction::LoadState));
    }
}
