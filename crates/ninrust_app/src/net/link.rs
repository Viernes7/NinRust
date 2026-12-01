//! Bridge between the network session and the emulation thread, plus the
//! lockstep bookkeeping that feeds it. The net layer never imports emulator
//! types: the UI glue implements [`EmuLink`].

use std::collections::BTreeMap;

use super::proto::{INPUT_REDUNDANCY, Message};

/// Commands the session needs from the emulator. Every call must be cheap and
/// non-blocking (it is made from the session thread).
pub trait EmuLink: Send {
    /// Enters lockstep: frames run only when every player's input is known.
    fn begin(&self, delay: u8);
    /// Supplies the input mask of `player` for `frame`.
    fn input(&self, frame: u32, player: u8, mask: u16);
    /// Leaves lockstep.
    fn end(&self);
    /// Asks for a snapshot; the answer comes back as `state_captured`.
    fn capture_state(&self);
    /// Loads the shared starting state (and battery RAM, if any).
    fn load_state(&self, frame: u32, state: Vec<u8>, sram: Option<Vec<u8>>);
    /// Enables or disables writing battery RAM to disk (guests: off).
    fn battery_writes(&self, on: bool);
}

/// Seats supported by any core.
pub const MAX_SEATS: usize = 4;
/// `first_frame` value of an input packet that carries no input: it only
/// announces the sender's UDP address and keeps the link alive.
pub const PUNCH: u32 = u32::MAX;
/// A CRC report is exchanged every this many frames (N8).
pub const CRC_INTERVAL: u32 = 60;
/// Frames of history kept per seat.
const KEEP: u32 = 128;
/// CRC entries kept per map.
const CRC_KEEP: usize = 16;

#[derive(Default)]
struct SeatInput {
    top: Option<u32>,
    hist: BTreeMap<u32, u16>,
}

/// Input history of every seat; reports each (seat, frame) only once.
#[derive(Default)]
pub struct InputBook {
    seats: [SeatInput; MAX_SEATS],
    floor: u32,
}

impl InputBook {
    /// Forgets everything; frames below `floor` are ignored from now on.
    pub fn reset(&mut self, floor: u32) {
        *self = Self {
            floor,
            ..Self::default()
        };
    }

    /// Stores `masks` (frame of the first one: `first`); returns the entries
    /// that were not known yet.
    pub fn record(&mut self, seat: u8, first: u32, masks: &[u16]) -> Vec<(u32, u16)> {
        let floor = self.floor;
        let Some(s) = self.seats.get_mut(seat as usize) else {
            return Vec::new();
        };
        let mut fresh = Vec::new();
        for (i, &m) in masks.iter().enumerate() {
            let Some(f) = first.checked_add(i as u32) else {
                break;
            };
            let too_old = s.top.is_some_and(|t| f.saturating_add(KEEP) < t);
            if f < floor || too_old || s.hist.contains_key(&f) {
                continue;
            }
            s.hist.insert(f, m);
            s.top = Some(s.top.map_or(f, |t| t.max(f)));
            fresh.push((f, m));
        }
        if let Some(t) = s.top {
            s.hist = s.hist.split_off(&t.saturating_sub(KEEP));
        }
        fresh
    }

    /// Records zero inputs for a seat from its last known frame (or `start`)
    /// up to `upto`.
    pub fn fill_zero(&mut self, seat: u8, start: u32, upto: u32) -> Vec<(u32, u16)> {
        let top = self.seats.get(seat as usize).and_then(|s| s.top);
        let from = top.map_or(start, |t| t.saturating_add(1)).max(self.floor);
        if from > upto {
            return Vec::new();
        }
        let n = (upto - from + 1).min(KEEP) as usize;
        self.record(seat, upto + 1 - n as u32, &vec![0; n])
    }

    /// Input packet with the latest consecutive masks of a seat.
    pub fn packet(&self, seat: u8) -> Option<Message> {
        let s = self.seats.get(seat as usize)?;
        let top = s.top?;
        let mut masks = Vec::new();
        let mut f = top;
        while masks.len() < INPUT_REDUNDANCY {
            match s.hist.get(&f) {
                Some(&m) => masks.push(m),
                None => break,
            }
            if f == 0 {
                break;
            }
            f -= 1;
        }
        masks.reverse();
        Some(Message::InputPacket {
            seat,
            first_frame: top + 1 - masks.len() as u32,
            masks,
        })
    }
}

/// Starts lockstep at `frame`: zero inputs for the delay window of every seat.
/// Returns the first frame the local player will provide.
pub fn start_lockstep(emu: &dyn EmuLink, book: &mut InputBook, frame: u32, delay: u8) -> u32 {
    book.reset(frame);
    emu.begin(delay);
    let zeros = vec![0u16; delay as usize];
    for seat in 0..MAX_SEATS as u8 {
        for (f, m) in book.record(seat, frame, &zeros) {
            emu.input(f, seat, m);
        }
    }
    frame.saturating_add(u32::from(delay))
}

/// Compares the frame checksums of this node with those of its peers.
#[derive(Default)]
pub struct CrcCheck {
    own: BTreeMap<u32, u32>,
    other: BTreeMap<(u32, u8), u32>,
}

impl CrcCheck {
    /// Forgets all reports.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Stores our checksum; returns the frame if a peer already disagreed.
    pub fn add_own(&mut self, frame: u32, crc: u32) -> Option<u32> {
        self.own.insert(frame, crc);
        while self.own.len() > CRC_KEEP {
            self.own.pop_first();
        }
        let bad = self
            .other
            .range((frame, 0)..=(frame, u8::MAX))
            .any(|(_, c)| *c != crc);
        bad.then_some(frame)
    }

    /// Stores a peer's checksum; returns the frame if it disagrees with ours.
    pub fn add_other(&mut self, seat: u8, frame: u32, crc: u32) -> Option<u32> {
        self.other.insert((frame, seat), crc);
        while self.other.len() > CRC_KEEP {
            self.other.pop_first();
        }
        self.own.get(&frame).filter(|c| **c != crc).map(|_| frame)
    }
}

/// Encoded packet that carries no input (see [`PUNCH`]).
pub fn punch_packet(seat: u8) -> Vec<u8> {
    Message::InputPacket {
        seat,
        first_frame: PUNCH,
        masks: vec![0],
    }
    .encode()
}
