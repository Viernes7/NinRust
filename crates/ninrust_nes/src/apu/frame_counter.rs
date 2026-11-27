//! Frame counter ($4017): sequencer for quarter/half-frame clocks and the frame IRQ.

use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use crate::region::Region;

/// Step positions (CPU cycles inside the sequence) of one region.
///
/// `quarter_1`, `both_2` and `quarter_3` are shared by both modes; the last
/// quarter+half clock is at `step_4` (4-step mode, one before the wrap) or
/// `step_5` (5-step mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTiming {
    /// First quarter-frame clock.
    pub quarter_1: u32,
    /// Quarter and half-frame clock.
    pub both_2: u32,
    /// Third quarter-frame clock.
    pub quarter_3: u32,
    /// Length of the 4-step sequence in CPU cycles.
    pub period_4: u32,
    /// Length of the 5-step sequence in CPU cycles.
    pub period_5: u32,
}

/// NTSC (2A03) frame counter timing.
pub const TIMING_NTSC: FrameTiming = FrameTiming {
    quarter_1: 7457,
    both_2: 14913,
    quarter_3: 22371,
    period_4: 29830,
    period_5: 37282,
};

/// PAL (2A07) frame counter timing.
pub const TIMING_PAL: FrameTiming = FrameTiming {
    quarter_1: 8313,
    both_2: 16627,
    quarter_3: 24939,
    period_4: 33254,
    period_5: 41566,
};

impl FrameTiming {
    /// Timing of `region`.
    pub fn of(region: Region) -> Self {
        match region {
            Region::Ntsc => TIMING_NTSC,
            Region::Pal => TIMING_PAL,
        }
    }
}

/// Units clocked by one frame-counter cycle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameEvents {
    /// Envelopes and triangle linear counter.
    pub quarter: bool,
    /// Length counters and sweep units.
    pub half: bool,
}

/// Frame counter state.
///
/// `counter` is the index of the next CPU cycle inside the sequence. A $4017
/// write resets it 3 (even APU cycle) or 4 (odd) ticks later; the tick on
/// which the reset happens is cycle 0 of the new sequence.
#[derive(Debug, Clone)]
pub struct FrameCounter {
    timing: FrameTiming,
    counter: u32,
    five_step: bool,
    inhibit: bool,
    irq: bool,
    /// The previous tick wrapped the 4-step sequence (the flag is set one more time).
    wrapped: bool,
    pending_delay: u8,
    pending_value: u8,
    last_value: u8,
}

impl Default for FrameCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameCounter {
    /// Creates an NTSC counter in 4-step mode, as after a $4017 write of 0.
    pub fn new() -> Self {
        Self::with_region(Region::Ntsc)
    }

    /// Creates a 4-step counter with the timing of `region`.
    pub fn with_region(region: Region) -> Self {
        Self {
            timing: FrameTiming::of(region),
            counter: 0,
            five_step: false,
            inhibit: false,
            irq: false,
            wrapped: false,
            pending_delay: 0,
            pending_value: 0,
            last_value: 0,
        }
    }

    /// Handles a $4017 write; `odd` is the parity of the APU cycle counter.
    pub fn write(&mut self, value: u8, odd: bool) {
        self.last_value = value;
        self.inhibit = value & 0x40 != 0;
        if self.inhibit {
            self.irq = false;
        }
        self.pending_value = value;
        self.pending_delay = if odd { 4 } else { 3 };
    }

    /// Reset button: rewrites the last $4017 value.
    pub fn reset(&mut self, odd: bool) {
        self.write(self.last_value, odd);
    }

    /// Frame IRQ flag.
    pub fn irq(&self) -> bool {
        self.irq
    }

    /// Clears the frame IRQ flag.
    pub fn clear_irq(&mut self) {
        self.irq = false;
    }

    /// Advances one CPU cycle and reports the units to clock.
    pub fn tick(&mut self) -> FrameEvents {
        let mut ev = FrameEvents::default();
        let wrapped = std::mem::take(&mut self.wrapped);
        if self.pending_delay > 0 {
            self.pending_delay -= 1;
            if self.pending_delay == 0 {
                self.five_step = self.pending_value & 0x80 != 0;
                self.counter = 0;
                if self.five_step {
                    ev.quarter = true;
                    ev.half = true;
                }
            }
        }
        let c = self.counter;
        let t = self.timing;
        let period = if self.five_step {
            t.period_5
        } else {
            t.period_4
        };
        if c == t.quarter_1 || c == t.quarter_3 {
            ev.quarter = true;
        } else if c == t.both_2 || c == period - 1 {
            ev.quarter = true;
            ev.half = true;
        }
        // Hardware sets the flag on three consecutive cycles: two before the end
        // of the sequence (29828 and 29829 NTSC) and the first cycle of the next
        // sequence (a wrap, not a $4017 reset).
        let flag_cycle = c + 2 == t.period_4 || c + 1 == t.period_4 || (c == 0 && wrapped);
        if !self.five_step && !self.inhibit && flag_cycle {
            self.irq = true;
        }
        self.counter = c + 1;
        if self.counter >= period {
            self.counter = 0;
            self.wrapped = true;
        }
        ev
    }

    /// Serializes the counter.
    pub fn save(&self, w: &mut StateWriter) {
        w.write_u32(self.counter);
        w.write_bool(self.five_step);
        w.write_bool(self.inhibit);
        w.write_bool(self.irq);
        w.write_u8(self.pending_delay | (u8::from(self.wrapped) << 7));
        w.write_u8(self.pending_value);
        w.write_u8(self.last_value);
    }

    /// Restores the counter.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let counter = r.read_u32()? % self.timing.period_5;
        self.five_step = r.read_bool()?;
        // A state saved in the other region may hold a position past this
        // region's 4-step sequence.
        self.counter = if self.five_step {
            counter
        } else {
            counter % self.timing.period_4
        };
        self.inhibit = r.read_bool()?;
        self.irq = r.read_bool()?;
        let packed = r.read_u8()?;
        self.wrapped = packed & 0x80 != 0;
        self.pending_delay = (packed & 0x7F).min(4);
        self.pending_value = r.read_u8()?;
        self.last_value = r.read_u8()?;
        Ok(())
    }
}
