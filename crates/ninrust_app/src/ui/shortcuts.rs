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

/// Every binding; F5/F6/F7/F8/F2 are reserved for later phases.
pub const TABLE: [(UiAction, KeyboardShortcut); 6] = [
    (UiAction::OpenRom, OPEN_ROM),
    (UiAction::TogglePause, PAUSE),
    (UiAction::Reset, RESET),
    (UiAction::ToggleFullscreen, FULLSCREEN),
    (UiAction::ToggleMute, MUTE),
    (UiAction::ExitFullscreen, ESCAPE),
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
    fn no_reserved_function_keys() {
        let reserved = [Key::F2, Key::F5, Key::F6, Key::F7, Key::F8];
        for (_, s) in TABLE.iter() {
            assert!(!reserved.contains(&s.logical_key));
        }
    }
}
