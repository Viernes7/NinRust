//! Recording and playback of input replays on the emulation thread.

use std::path::{Path, PathBuf};

use ninrust_core::{InputState, Replay, System};

use crate::error::{AppError, AppResult};
use crate::storage::atomic::write_atomic;

/// Result of finishing a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// Written file.
    pub path: PathBuf,
    /// Recorded frames.
    pub frames: u32,
    /// CRC-32 of the current frame.
    pub frame_crc32: u32,
}

/// An in-progress recording.
pub struct Recorder {
    path: PathBuf,
    replay: Replay,
}

impl Recorder {
    /// Captures the current state of `system` as the replay start.
    pub fn start(system: &dyn System, path: PathBuf) -> Self {
        Self {
            path,
            replay: Replay::new(system.players(), system.save_state()),
        }
    }

    /// Stores the input of one frame; false when the replay is now full.
    pub fn record(&mut self, input: InputState) -> bool {
        self.replay.push(input)
    }

    /// Writes the replay file and reports what was recorded.
    pub fn finish(self, system: &dyn System) -> AppResult<Recorded> {
        write_atomic(&self.path, &self.replay.encode())?;
        Ok(Recorded {
            path: self.path,
            frames: u32::try_from(self.replay.len()).unwrap_or(u32::MAX),
            frame_crc32: system.frame().crc32(),
        })
    }
}

/// An in-progress playback.
pub struct Player {
    replay: Replay,
    next: usize,
}

impl Player {
    /// Reads and decodes the replay file at `path`.
    pub fn open(path: &Path) -> AppResult<Self> {
        let data = std::fs::read(path).map_err(|e| AppError::io(path, e))?;
        Ok(Self::new(Replay::decode(&data)?))
    }

    /// Wraps an already decoded replay.
    pub fn new(replay: Replay) -> Self {
        Self { replay, next: 0 }
    }

    /// Restores the replay's start state into `system`.
    pub fn start(&self, system: &mut dyn System) -> AppResult<()> {
        system.load_state(self.replay.start_state())?;
        Ok(())
    }

    /// Total frames in the replay.
    pub fn total(&self) -> u32 {
        u32::try_from(self.replay.len()).unwrap_or(u32::MAX)
    }

    /// Input of the next frame, `None` at the end.
    pub fn next_input(&mut self) -> Option<InputState> {
        let input = self.replay.frame(self.next)?;
        self.next += 1;
        Some(input)
    }

    /// Frames played so far.
    pub fn played(&self) -> u32 {
        u32::try_from(self.next).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ninrust_core::{Button, TestPatternSystem};

    fn input_for(i: u32) -> InputState {
        let mut s = InputState::new();
        match i % 4 {
            0 => s.press(0, Button::Right),
            1 => s.press(0, Button::Down),
            2 => s.press(0, Button::Left),
            _ => {}
        }
        s
    }

    #[test]
    fn record_then_play_matches() {
        let path = std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("rr-{}", std::process::id()))
            .join("a.rpl");
        let mut a = TestPatternSystem::new();
        a.run_frame(&input_for(0));
        let mut rec = Recorder::start(&a, path.clone());
        for i in 0..40 {
            let input = input_for(i);
            assert!(rec.record(input));
            a.run_frame(&input);
        }
        let done = rec.finish(&a).expect("finish");
        assert_eq!(done.frames, 40);

        let mut b = TestPatternSystem::new();
        let mut player = Player::open(&path).expect("open");
        player.start(&mut b).expect("start");
        while let Some(input) = player.next_input() {
            b.run_frame(&input);
        }
        assert_eq!(player.played(), 40);
        assert_eq!(b.frame().crc32(), done.frame_crc32);
    }

    #[test]
    fn two_player_replay_round_trips() {
        let mut replay = Replay::new(2, vec![7]);
        let mut input = InputState::new();
        input.press(0, Button::A);
        input.press(1, Button::Left);
        assert!(replay.push(input));
        let decoded = Replay::decode(&replay.encode()).expect("decode");
        assert_eq!(decoded.players(), 2);
        let mut player = Player::new(decoded);
        let got = player.next_input().expect("frame");
        assert!(got.is_pressed(0, Button::A));
        assert!(got.is_pressed(1, Button::Left));
        assert!(!got.is_pressed(0, Button::Left));
    }
    #[test]
    fn missing_file_is_error() {
        assert!(Player::open(Path::new("/nonexistent/x.rpl")).is_err());
    }
}
