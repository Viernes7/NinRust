//! Replay (recording/playback) state kept by the UI.

use std::time::{SystemTime, UNIX_EPOCH};

use super::messages::Messages;
use super::session::Session;
use crate::emu::{EmuCommand, EmuEvent};
use crate::texts;

/// Whether a recording or a playback is in progress.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReplayFlags {
    /// A recording is running.
    pub recording: bool,
    /// A replay is playing.
    pub playing: bool,
}

impl ReplayFlags {
    /// Updates the flags from an event; returns true when it was a replay event.
    pub fn apply(&mut self, event: &EmuEvent) -> bool {
        match event {
            EmuEvent::RecordingStarted => self.recording = true,
            EmuEvent::RecordingSaved { .. } => self.recording = false,
            EmuEvent::PlaybackStarted { .. } => self.playing = true,
            EmuEvent::PlaybackFinished { .. } => self.playing = false,
            _ => return false,
        }
        true
    }
}

/// Pushes the info message of a replay event.
pub fn announce(event: &EmuEvent, messages: &mut Messages) {
    match event {
        EmuEvent::RecordingStarted => messages.info(texts::RECORDING_STARTED),
        EmuEvent::RecordingSaved {
            path,
            frames,
            frame_crc32,
        } => messages.info(texts::recording_saved(
            &path.display().to_string(),
            *frames,
            *frame_crc32,
        )),
        EmuEvent::PlaybackStarted { frames } => messages.info(texts::playback_started(*frames)),
        EmuEvent::PlaybackFinished {
            frames,
            frame_crc32,
        } => messages.info(texts::playback_finished(*frames, *frame_crc32)),
        _ => {}
    }
}

/// Starts or stops recording.
pub fn toggle_recording(session: &Session, flags: ReplayFlags) {
    if flags.recording {
        session.send(EmuCommand::StopRecording);
    } else if let Some(stem) = session.rom_stem() {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = session.paths.replay_file(stem, secs);
        session.send(EmuCommand::StartRecording { path });
    }
}

/// Asks for a replay file and plays it.
pub fn play_replay(session: &Session) {
    if !session.has_rom() {
        return;
    }
    let dir = session.paths.replays_dir();
    if let Some(path) = super::dialogs::pick_replay(Some(&dir)) {
        session.send(EmuCommand::PlayReplay { path });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn events_drive_flags() {
        let mut f = ReplayFlags::default();
        assert!(f.apply(&EmuEvent::RecordingStarted));
        assert!(f.recording && !f.playing);
        assert!(f.apply(&EmuEvent::PlaybackStarted { frames: 3 }));
        assert!(f.playing);
        let saved = EmuEvent::RecordingSaved {
            path: PathBuf::from("a.rpl"),
            frames: 1,
            frame_crc32: 2,
        };
        assert!(f.apply(&saved));
        assert!(!f.recording && f.playing);
        let done = EmuEvent::PlaybackFinished {
            frames: 3,
            frame_crc32: 0,
        };
        assert!(f.apply(&done));
        assert_eq!(f, ReplayFlags::default());
        assert!(!f.apply(&EmuEvent::StateSaved(0)));
    }
}
