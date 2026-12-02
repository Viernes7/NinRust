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
        --region <r>         NES region: auto (default), ntsc or pal (headless only)
        --dump-at <list>     Comma-separated frame numbers to dump as PPM (needs --dump-dir)
        --dump-dir <dir>     Folder for the f<NNNNN>.ppm images of --dump-at
        --press-start <n>    Press Start for 6 frames every n frames (not with --input)";

/// Usage error: `--press-start` conflicts with a replay.
pub const PRESS_START_WITH_INPUT: &str = "--press-start cannot be combined with --input.";
/// Usage error: `--dump-at` and `--dump-dir` go together.
pub const DUMP_AT_NEEDS_DIR: &str = "--dump-at and --dump-dir must be used together.";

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
pub const KEY_SETUP_TITLE: &str = "Configure keys";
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

/// Label of the system selector in the key window.
pub const KEY_SYSTEM_LABEL: &str = "System";
/// Tab of player 1 in the key window.
pub const KEY_TAB_P1: &str = "Player 1";
/// Tab of player 2 in the key window.
pub const KEY_TAB_P2: &str = "Player 2";
/// Button restoring the default keys of the shown player.
pub const KEY_DEFAULTS: &str = "Defaults";
/// Button unbinding one key.
pub const KEY_CLEAR: &str = "Clear";
/// Legend of the red conflict color.
pub const KEY_LEGEND_SAME: &str = "Red: key used twice by this player.";
/// Legend of the yellow conflict color.
pub const KEY_LEGEND_CROSS: &str = "Yellow: key also used by the other player.";
/// Note shown for systems without a second player.
pub const KEY_ONE_PLAYER_ONLY: &str = "This system has a single player.";

/// Message for a key rejected because a global shortcut uses it.
pub fn key_reserved(key: &str) -> String {
    format!("{key} is reserved for a shortcut; pick another key.")
}

/// Message for a configuration that could not be saved.
pub fn keys_not_saved(reason: &str) -> String {
    format!("Could not save the keys: {reason}")
}

/// Warning for an unusable player 2 key.
pub fn unusable_key_p2(button: &str, name: &str) -> String {
    format!("Player 2 key \"{name}\" for {button} is not usable; left unbound.")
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

/// Menu hint: network play needs a loaded game.
pub const NET_NEED_GAME: &str = "Open a game first to host or join a network game.";
/// Menu hint: the system has no network play.
pub const NET_UNSUPPORTED: &str =
    "Network play is not available for Game Boy, Game Boy Color or Game Boy Advance games.";
/// Menu hint: the game has a single player.
pub const NET_ONE_PLAYER: &str = "This game supports only one player.";
/// Note in the host window.
pub const NET_FIREWALL: &str = "Windows Firewall may ask for permission the first time you host a game. Allow access on private networks.";
/// Message after leaving a network game.
pub const NET_LEFT: &str = "You left the network game.";
/// Message when lockstep starts.
pub const NET_STARTED: &str = "Network game started.";
/// Message after asking the guests to resynchronise.
pub const NET_RESYNC: &str = "Resynchronising players\u{2026}";
/// Status bar: checksums differ.
pub const NET_DESYNC: &str = "Out of sync";
/// Message when the emulator is not running while hosting or joining.
pub const NET_NO_EMU: &str = "No game is running.";
/// Message when a pending join could not load its game.
pub const NET_ROM_FAILED: &str = "Could not open the game of that party.";
/// Message when a chosen file is not the party's game.
pub const NET_ROM_MISMATCH: &str =
    "That file is not the game of this party (checksum or size differs).";

/// Status bar: waiting for the listed players (1-based).
pub fn net_waiting(players: &[u8]) -> String {
    let list: Vec<String> = players.iter().map(u8::to_string).collect();
    let noun = if players.len() == 1 {
        "player"
    } else {
        "players"
    };
    format!("Waiting for {noun} {}\u{2026}", list.join(", "))
}

/// Message when a player takes a seat.
pub fn net_joined(name: &str) -> String {
    format!("{name} joined the game.")
}

/// Message when a player leaves.
pub fn net_player_left(name: &str) -> String {
    format!("{name} left the game.")
}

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
