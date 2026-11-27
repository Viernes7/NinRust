//! User-visible strings of the frontend (English).

/// Application name.
pub const APP_NAME: &str = "NinRust";
/// Application version from Cargo.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Message shown when the GUI is requested but not implemented yet.
pub const GUI_NOT_AVAILABLE: &str =
    "The graphical interface is not available yet. Use --headless or --inspect.";
/// Message shown when a ROM is given in headless mode.
pub const ROM_LOADING_NOT_AVAILABLE: &str = "Loading ROMs in headless mode is not available yet.";
/// Message shown when a replay file is given.
pub const REPLAY_NOT_AVAILABLE: &str = "Replays (--input) are not available yet.";

/// Usage error: `--inspect` mixed with other options.
pub const INSPECT_ALONE: &str = "--inspect cannot be combined with other options.";
/// Usage error: two ROM paths.
pub const TWO_ROMS: &str = "Only one ROM path can be given.";
/// Usage error: `--frames` must be positive.
pub const FRAMES_ZERO: &str = "--frames must be greater than zero.";

/// Full help text.
pub const USAGE: &str = "\
NinRust - offline multi-system emulator

USAGE:
    ninrust [OPTIONS] [ROM]

OPTIONS:
    -h, --help               Show this help
    -V, --version            Show the version
        --inspect <dir>      List the ROMs found under a folder
        --headless           Run without a window
        --rom <path>         ROM to load
        --frames <n>         Frames to run in headless mode (default 60)
        --input <file>       Input replay file (headless only)
        --dump-frame <file>  Write the last frame as PPM (headless only)
        --print-hash         Print the report (headless only)
        --serial-out <file>  Write serial output bytes (headless only)
        --load-state <file>  Load a save state before running (headless only)
        --save-state <file>  Write a save state after running (headless only)
        --region <r>         NES region: auto (default), ntsc or pal (headless only)";

/// Usage error for an unknown flag.
pub fn unknown_flag(flag: &str) -> String {
    format!("Unknown option \"{flag}\". Use --help to see the valid options.")
}

/// Usage error for a flag without its value.
pub fn missing_value(flag: &str) -> String {
    format!("Option {flag} requires a value.")
}

/// Usage error for an invalid number.
pub fn bad_number(flag: &str, value: &str) -> String {
    format!("Invalid value \"{value}\" for {flag}: expected a positive integer.")
}

/// Usage error for an invalid `--region` value.
pub fn bad_region(value: &str) -> String {
    format!("Invalid value \"{value}\" for --region: expected auto, ntsc or pal.")
}

/// Usage error for a headless-only flag used without `--headless`.
pub fn needs_headless(flag: &str) -> String {
    format!("Option {flag} can only be used together with --headless.")
}

// ----- Graphical interface (F1.7) -----

/// Window title.
pub const WINDOW_TITLE: &str = "NinRust";
/// About window text.
pub const ABOUT_TEXT: &str = "Educational multi-system emulator. Offline. MIT license.";
/// Title of the key configuration window.
pub const KEY_SETUP_TITLE: &str = "Configure keys \u{2014} Game Boy";
/// Hint shown while waiting for a key press.
pub const KEY_CAPTURE_HINT: &str = "Press a key\u{2026} (Esc to cancel)";
/// Dialog title for opening a ROM.
pub const OPEN_ROM_TITLE: &str = "Open ROM";

/// Message for audio that could not be opened.
pub fn audio_unavailable(reason: &str) -> String {
    format!("Audio is unavailable: {reason}")
}

/// Message for a gamepad subsystem that could not start.
pub fn gamepad_unavailable(reason: &str) -> String {
    format!("Gamepad support is unavailable: {reason}")
}

/// Message for a ROM that was loaded.
pub fn rom_loaded(name: &str) -> String {
    format!("Loaded \"{name}\".")
}

/// Warning for an unknown key name in the configuration.
pub fn unknown_key(button: &str, name: &str, fallback: &str) -> String {
    format!("Unknown key \"{name}\" for {button}; using \"{fallback}\".")
}

// ----- Persistence (F3) -----

/// Info after a save state was written.
pub fn state_saved(slot: u8) -> String {
    format!("State saved to slot {slot}.")
}

/// Info after a save state was restored.
pub fn state_loaded(slot: u8) -> String {
    format!("State loaded from slot {slot}.")
}

/// Warning when loading a slot that has no file.
pub fn state_slot_empty(slot: u8) -> String {
    format!("Slot {slot} is empty.")
}

/// Info after the active slot changed.
pub fn state_slot_selected(slot: u8) -> String {
    format!("Save state slot {slot} selected.")
}

/// Error when a save state could not be written or read.
pub fn state_failed(slot: u8, reason: &str) -> String {
    format!("Save state slot {slot} failed: {reason}")
}

/// Error when battery RAM could not be written.
pub fn battery_save_failed(reason: &str) -> String {
    format!("Could not write the battery save: {reason}")
}

/// Warning when an existing battery save could not be restored.
pub fn battery_load_failed(reason: &str) -> String {
    format!("Could not load the battery save: {reason}")
}

// ----- Replays (F4) -----

/// Dialog title for opening a replay.
pub const OPEN_REPLAY_TITLE: &str = "Play replay";
/// Info when a recording starts.
pub const RECORDING_STARTED: &str = "Recording started.";

/// Info after a recording was written.
pub fn recording_saved(path: &str, frames: u32, frame_crc32: u32) -> String {
    format!("Recording saved: {frames} frames, final frame CRC {frame_crc32:08X}, \"{path}\".")
}

/// Info when a replay starts playing.
pub fn playback_started(frames: u32) -> String {
    format!("Playing replay: {frames} frames.")
}

/// Info when a replay ends.
pub fn playback_finished(frames: u32, frame_crc32: u32) -> String {
    format!("Replay finished: {frames} frames, final frame CRC {frame_crc32:08X}.")
}

/// Error when a replay could not be recorded, written or played.
pub fn replay_failed(reason: &str) -> String {
    format!("Replay failed: {reason}")
}

/// Usage error: `--input` cannot be combined with `--load-state`.
pub const INPUT_WITH_LOAD_STATE: &str =
    "--input cannot be combined with --load-state: the replay has its own start state.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_mentions_every_flag() {
        for f in [
            "--help",
            "-h",
            "--version",
            "-V",
            "--inspect",
            "--headless",
            "--rom",
            "--frames",
            "--input",
            "--dump-frame",
            "--print-hash",
            "--serial-out",
            "--load-state",
            "--save-state",
            "--region",
        ] {
            assert!(USAGE.contains(f), "missing {f}");
        }
    }
}
