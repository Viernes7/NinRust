//! Input replay container (`.rpl`): a start state plus one input per frame.
//!
//! Layout (little endian): magic "NRPL"(4) version(u16) players(u8)
//! flags(u8) frame_count(u32) start_state(blob: u32 length + bytes)
//! then, per frame, `players` button masks (u16). The start state is a
//! complete save state (NRST), so it already identifies system and ROM.
//!
//! Version 1 has `flags = 0` and no pointer data. Version 2 is written only
//! when some frame has a non-default pointer: header flags bit 0 means pointer
//! data is present, and each frame then appends `x: u16, y: u16, flags: u8`
//! after its masks (flags bit 0 on_screen, bit 1 trigger, bit 2 start). All
//! other flag bits must be zero. A replay without pointer data is encoded as
//! exactly the version 1 bytes.

use crate::error::{CoreError, CoreResult};
use crate::input::{InputState, MAX_PLAYERS, PointerState};
use crate::state_format::{StateReader, StateWriter};

/// Magic bytes at the start of every replay.
pub const REPLAY_MAGIC: [u8; 4] = *b"NRPL";
/// Newest replay format version (2 adds pointer data; 1 is still read/written
/// when no frame has a pointer).
pub const REPLAY_VERSION: u16 = 2;
const FLAG_POINTER: u8 = 1;
/// Longest replay accepted: 24 hours at 60 frames per second.
pub const MAX_REPLAY_FRAMES: usize = 60 * 60 * 60 * 24;

/// A recorded session: the state it starts from and the input of each frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replay {
    players: u8,
    start_state: Vec<u8>,
    frames: Vec<InputState>,
}

fn invalid(msg: &str) -> CoreError {
    CoreError::InvalidReplay(msg.to_string())
}

impl Replay {
    /// Creates an empty replay; `players` is clamped to 1..=MAX_PLAYERS.
    pub fn new(players: u8, start_state: Vec<u8>) -> Self {
        let max = u8::try_from(MAX_PLAYERS).unwrap_or(u8::MAX);
        Self {
            players: players.clamp(1, max),
            start_state,
            frames: Vec::new(),
        }
    }

    /// Number of players whose input is stored.
    pub fn players(&self) -> u8 {
        self.players
    }

    /// Save state the replay starts from.
    pub fn start_state(&self) -> &[u8] {
        &self.start_state
    }

    /// Recorded inputs, one per frame.
    pub fn frames(&self) -> &[InputState] {
        &self.frames
    }

    /// Input of frame `index`, if recorded.
    pub fn frame(&self, index: usize) -> Option<InputState> {
        self.frames.get(index).copied()
    }

    /// Number of recorded frames.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Whether no frame was recorded.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Appends one frame; returns false (and stores nothing) when full.
    /// Players beyond [`Replay::players`] are not stored.
    pub fn push(&mut self, input: InputState) -> bool {
        if self.frames.len() >= MAX_REPLAY_FRAMES {
            return false;
        }
        let mut kept = InputState::new();
        for p in 0..usize::from(self.players) {
            kept.set_mask(p, input.mask(p));
        }
        kept.set_pointer(input.pointer());
        self.frames.push(kept);
        true
    }

    /// Serializes the replay (version 1 unless a frame has pointer data).
    pub fn encode(&self) -> Vec<u8> {
        let has_pointer = self
            .frames
            .iter()
            .any(|f| f.pointer() != PointerState::default());
        let mut w = StateWriter::new();
        w.write_bytes(&REPLAY_MAGIC);
        w.write_u16(if has_pointer { 2 } else { 1 });
        w.write_u8(self.players);
        w.write_u8(if has_pointer { FLAG_POINTER } else { 0 });
        w.write_u32(u32::try_from(self.frames.len()).unwrap_or(u32::MAX));
        w.write_blob(&self.start_state);
        for f in &self.frames {
            for p in 0..usize::from(self.players) {
                w.write_u16(f.mask(p));
            }
            if has_pointer {
                let p = f.pointer();
                w.write_u16(p.x);
                w.write_u16(p.y);
                w.write_u8(
                    u8::from(p.on_screen) | u8::from(p.trigger) << 1 | u8::from(p.start) << 2,
                );
            }
        }
        w.into_bytes()
    }

    /// Parses a replay produced by [`Replay::encode`] (versions 1 and 2).
    pub fn decode(data: &[u8]) -> CoreResult<Self> {
        let short = |_| invalid("The replay file is truncated.");
        let mut r = StateReader::new(data);
        if r.read_bytes(4).map_err(short)? != REPLAY_MAGIC {
            return Err(invalid("Not a NinRust replay file."));
        }
        let version = r.read_u16().map_err(short)?;
        if version != 1 && version != REPLAY_VERSION {
            return Err(invalid("Unsupported replay version."));
        }
        let players = r.read_u8().map_err(short)?;
        let flags = r.read_u8().map_err(short)?;
        let allowed = if version == 1 { 0 } else { FLAG_POINTER };
        if players == 0 || usize::from(players) > MAX_PLAYERS || flags & !allowed != 0 {
            return Err(invalid("Invalid replay header."));
        }
        let has_pointer = flags & FLAG_POINTER != 0;
        let count = usize::try_from(r.read_u32().map_err(short)?).unwrap_or(usize::MAX);
        if count > MAX_REPLAY_FRAMES {
            return Err(invalid("The replay is too long."));
        }
        let start_state = r.read_blob().map_err(short)?.to_vec();
        let frame_len = usize::from(players) * 2 + if has_pointer { 5 } else { 0 };
        if r.remaining() != count * frame_len {
            return Err(invalid("The replay frame data has the wrong size."));
        }
        let mut frames = Vec::with_capacity(count);
        for _ in 0..count {
            let mut s = InputState::new();
            for p in 0..usize::from(players) {
                s.set_mask(p, r.read_u16().map_err(short)?);
            }
            if has_pointer {
                let x = r.read_u16().map_err(short)?;
                let y = r.read_u16().map_err(short)?;
                let f = r.read_u8().map_err(short)?;
                if f & !7 != 0 {
                    return Err(invalid("Invalid replay pointer flags."));
                }
                s.set_pointer(PointerState {
                    x,
                    y,
                    on_screen: f & 1 != 0,
                    trigger: f & 2 != 0,
                    start: f & 4 != 0,
                });
            }
            frames.push(s);
        }
        Ok(Self {
            players,
            start_state,
            frames,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Button;

    fn sample() -> Replay {
        let mut r = Replay::new(1, vec![1, 2, 3, 4]);
        for i in 0..50u16 {
            let mut s = InputState::new();
            s.set_mask(0, i * 7);
            s.press(1, Button::A);
            assert!(r.push(s));
        }
        r
    }

    #[test]
    fn round_trip_keeps_only_stored_players() {
        let r = sample();
        let back = Replay::decode(&r.encode()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.len(), 50);
        assert_eq!(back.frame(3).map(|s| s.mask(0)), Some(21));
        assert_eq!(back.frame(3).map(|s| s.mask(1)), Some(0));
        assert_eq!(back.start_state(), &[1, 2, 3, 4]);
    }

    #[test]
    fn rejects_damaged_files() {
        let good = sample().encode();
        assert!(Replay::decode(b"NOPE").is_err());
        assert!(Replay::decode(&good[..good.len() - 1]).is_err());
        let mut extra = good.clone();
        extra.push(0);
        assert!(Replay::decode(&extra).is_err());
        let mut bad_players = good;
        bad_players[6] = 0;
        assert!(matches!(
            Replay::decode(&bad_players),
            Err(CoreError::InvalidReplay(_))
        ));
    }

    #[test]
    fn players_are_clamped() {
        assert_eq!(Replay::new(0, Vec::new()).players(), 1);
        assert_eq!(Replay::new(9, Vec::new()).players(), 4);
        assert!(Replay::new(1, Vec::new()).is_empty());
    }
}

#[cfg(test)]
#[path = "tests_replay.rs"]
mod tests_replay;
