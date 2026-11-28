//! Opposing d-pad direction filter ("last pressed wins").
//!
//! A keyboard can hold Left+Right (or Up+Down) at once, which a real d-pad
//! cannot. Many games misbehave when they see it, so the frontend resolves
//! each axis before the input reaches the emulator.

use ninrust_core::{Button, InputState, MAX_PLAYERS};

/// Which side of an axis currently wins while both are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Negative,
    Positive,
}

/// Memory of one axis (for example Left/Right) of one player.
#[derive(Debug, Clone, Copy, Default)]
struct Axis {
    prev_negative: bool,
    prev_positive: bool,
    /// Winner while both sides are held; `None` releases both.
    winner: Option<Side>,
}

impl Axis {
    /// Resolves the raw state of both sides into the `(negative, positive)` output.
    fn resolve(&mut self, negative: bool, positive: bool) -> (bool, bool) {
        let new_negative = negative && !self.prev_negative;
        let new_positive = positive && !self.prev_positive;
        self.prev_negative = negative;
        self.prev_positive = positive;
        if negative && positive {
            match (new_negative, new_positive) {
                (true, false) => self.winner = Some(Side::Negative),
                (false, true) => self.winner = Some(Side::Positive),
                (true, true) => self.winner = None,
                (false, false) => {}
            }
            (
                self.winner == Some(Side::Negative),
                self.winner == Some(Side::Positive),
            )
        } else {
            self.winner = if negative {
                Some(Side::Negative)
            } else if positive {
                Some(Side::Positive)
            } else {
                None
            };
            (negative, positive)
        }
    }
}

/// Filters opposing directions of every player; keep one instance per input source.
///
/// Only player 0 is fed by the GUI, but the filter keeps separate memory for
/// every player so it stays correct if more are added.
#[derive(Debug, Clone, Default)]
pub struct OpposingFilter {
    horizontal: [Axis; MAX_PLAYERS],
    vertical: [Axis; MAX_PLAYERS],
}

impl OpposingFilter {
    /// Creates a filter with no direction remembered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets all remembered directions (use together with an input reset).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns `raw` with at most one direction held per axis; the most recently
    /// pressed one wins and pressing both in the same call releases both.
    pub fn apply(&mut self, raw: InputState) -> InputState {
        let mut out = raw;
        for player in 0..MAX_PLAYERS {
            let (left, right) = self.horizontal[player].resolve(
                raw.is_pressed(player, Button::Left),
                raw.is_pressed(player, Button::Right),
            );
            out.set(player, Button::Left, left);
            out.set(player, Button::Right, right);
            let (up, down) = self.vertical[player].resolve(
                raw.is_pressed(player, Button::Up),
                raw.is_pressed(player, Button::Down),
            );
            out.set(player, Button::Up, up);
            out.set(player, Button::Down, down);
        }
        out
    }
}

#[cfg(test)]
#[path = "opposing_tests.rs"]
mod tests;
