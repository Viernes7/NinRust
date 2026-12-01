//! Per-frame, per-player input buffer used by lockstep netplay.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ninrust_core::InputState;

/// Most seats a lockstep session can have.
pub const MAX_SEATS: usize = 4;
/// Frames ahead of the current one that are buffered at most.
const MAX_AHEAD: u32 = 1024;
/// Time without inputs before a stall is reported.
const STALL_REPORT: Duration = Duration::from_secs(1);

/// Inputs gathered for each future frame.
#[derive(Debug)]
pub struct Lockstep {
    delay: u8,
    seats: u8,
    /// First frame of the session; frames `start..start + delay` use empty input.
    start: u32,
    pending: BTreeMap<u32, [Option<u16>; MAX_SEATS]>,
    stalled_since: Option<Instant>,
}

impl Lockstep {
    /// Creates a buffer for `seats` players (clamped to 1..=4) starting at frame 0.
    pub fn new(delay: u8, seats: u8) -> Self {
        Self {
            delay,
            seats: seats.clamp(1, MAX_SEATS as u8),
            start: 0,
            pending: BTreeMap::new(),
            stalled_since: None,
        }
    }

    /// Creates a buffer whose first frame is `start` (after a state load).
    pub fn starting_at(delay: u8, seats: u8, start: u32) -> Self {
        let mut ls = Self::new(delay, seats);
        ls.restart_at(start);
        ls
    }

    /// Moves the first frame of the session to `frame` and drops older inputs.
    pub fn restart_at(&mut self, frame: u32) {
        self.start = frame;
        self.discard_before(frame);
    }

    /// First frame that needs real inputs (the end of the delay window).
    fn first_real(&self) -> u32 {
        self.start.saturating_add(u32::from(self.delay))
    }

    /// Stores the mask of `player` for `frame`. Inputs for frames already run,
    /// unknown seats or frames too far ahead are ignored.
    pub fn push(&mut self, current: u32, frame: u32, player: u8, mask: u16) {
        if player >= self.seats || frame < current || frame - current > MAX_AHEAD {
            return;
        }
        let entry = self.pending.entry(frame).or_insert([None; MAX_SEATS]);
        entry[usize::from(player)] = Some(mask);
    }

    /// Bit per seat whose input for `frame` has not arrived (0 = ready).
    pub fn missing(&self, frame: u32) -> u8 {
        if frame < self.first_real() {
            return 0;
        }
        let entry = self.pending.get(&frame);
        (0..self.seats)
            .filter(|&p| entry.is_none_or(|e| e[usize::from(p)].is_none()))
            .fold(0, |acc, p| acc | (1 << p))
    }

    /// Takes the input of `frame` when every seat has provided it.
    pub fn take(&mut self, frame: u32) -> Option<InputState> {
        if self.missing(frame) != 0 {
            return None;
        }
        let mut input = InputState::new();
        if frame >= self.first_real()
            && let Some(entry) = self.pending.get(&frame)
        {
            for p in 0..self.seats {
                input.set_mask(usize::from(p), entry[usize::from(p)].unwrap_or(0));
            }
        }
        self.pending = self.pending.split_off(&frame.saturating_add(1));
        self.stalled_since = None;
        Some(input)
    }

    /// Drops buffered inputs older than `frame` (after a state load).
    pub fn discard_before(&mut self, frame: u32) {
        self.pending = self.pending.split_off(&frame);
        self.stalled_since = None;
    }

    /// Returns the missing-seats mask once per [`STALL_REPORT`] of waiting.
    pub fn poll_stall(&mut self, frame: u32) -> Option<u8> {
        let missing = self.missing(frame);
        if missing == 0 {
            self.stalled_since = None;
            return None;
        }
        let since = *self.stalled_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= STALL_REPORT {
            self.stalled_since = Some(Instant::now());
            return Some(missing);
        }
        None
    }
}
