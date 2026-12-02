//! Four-player adapters: Sega Team Player (one port, TH/TR handshake) and
//! EA 4-Way Play (two ports, pad selected through port 2 data bits 4-6).
//!
//! Team Player nibble sequence (handshake: TH low, every TR toggle advances,
//! TL mirrors TR; TH high resets): 0 = `3`, 1 = `F` (adapter id), 2-5 = pad
//! types (0 = three-button), then two nibbles per pad (`RLDU`, `SACB`, active
//! low), `F` afterwards. 4-Way Play: data bits 4-6 of port 2 select pad 0-3
//! (7 = none) and port 1 then reads that pad. Both are reconstructed from the
//! public descriptions; every pad is treated as three-button. 4-Way Play was
//! verified against Mega Bomberman (it probes with port 2 data `0x7C`, expects
//! a read with D0 = D1 = 0, then polls pads 0-3 with port 2 data `0x0C`-`0x3C`).
//! The Team Player handshake is unverified against a real game.

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

use super::pad::{Pad, button};

/// Which adapter is plugged in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterKind {
    /// Sega Team Player on port 1.
    TeamPlayer,
    /// EA 4-Way Play on ports 1 and 2.
    FourWayPlay,
}

/// Four pads behind an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Multipad {
    kind: AdapterKind,
    pads: [Pad; 4],
    /// Team Player nibble index.
    counter: u8,
    /// Previous TR level (Team Player).
    last_tr: bool,
    /// Selected pad (4-Way Play, 7 = none).
    latch: u8,
}

fn level(data: u8, ctrl: u8, bit: u8) -> bool {
    ctrl & bit == 0 || data & bit != 0
}

impl Multipad {
    /// Creates an adapter with four three-button pads released.
    pub fn new(kind: AdapterKind) -> Self {
        Self {
            kind,
            pads: [(); 4].map(|()| Pad::new(false)),
            counter: 0,
            last_tr: true,
            latch: 7,
        }
    }

    /// The adapter type.
    pub fn kind(&self) -> AdapterKind {
        self.kind
    }

    /// Sets the pressed buttons of pad 0..=3.
    pub fn set_buttons(&mut self, pad: usize, mask: u16) {
        if let Some(p) = self.pads.get_mut(pad) {
            p.buttons = mask;
        }
    }

    fn nibble(&self, n: u8) -> u8 {
        let rel = |b: u16, m: u16| u8::from(b & m == 0);
        match n {
            0 => 0x3,
            1 => 0xF,
            2..=5 => 0,
            6..=13 => {
                let b = self.pads[usize::from(n - 6) / 2].buttons;
                if n % 2 == 0 {
                    rel(b, button::UP)
                        | rel(b, button::DOWN) << 1
                        | rel(b, button::LEFT) << 2
                        | rel(b, button::RIGHT) << 3
                } else {
                    rel(b, button::B)
                        | rel(b, button::C) << 1
                        | rel(b, button::A) << 2
                        | rel(b, button::START) << 3
                }
            }
            _ => 0xF,
        }
    }

    /// Observes a write to port 1's registers (`data`/`ctrl` after the write).
    pub fn write_port1(&mut self, data: u8, ctrl: u8) {
        match self.kind {
            AdapterKind::TeamPlayer => {
                let tr = level(data, ctrl, 0x20);
                if level(data, ctrl, 0x40) {
                    self.counter = 0;
                } else if tr != self.last_tr {
                    self.counter = self.counter.saturating_add(1);
                }
                self.last_tr = tr;
            }
            AdapterKind::FourWayPlay => {
                for p in &mut self.pads {
                    p.data = data;
                    p.ctrl = ctrl;
                }
            }
        }
    }

    /// Observes a write to port 2's registers (4-Way Play pad select).
    pub fn write_port2(&mut self, data: u8, ctrl: u8) {
        if self.kind == AdapterKind::FourWayPlay {
            self.latch = ((data | !ctrl) >> 4) & 7;
        }
    }

    /// Reads port 1's data register.
    pub fn read_port1(&self, data: u8, ctrl: u8) -> u8 {
        let pins = match self.kind {
            AdapterKind::TeamPlayer => {
                let tr = level(data, ctrl, 0x20);
                let th = level(data, ctrl, 0x40);
                u8::from(th) << 6
                    | u8::from(tr) << 5
                    | u8::from(tr) << 4
                    | self.nibble(self.counter)
            }
            AdapterKind::FourWayPlay => {
                // Latch 7 is the detection read: D0 and D1 (Up and Down) low
                // at the same time, which no pad can produce.
                return match self.pads.get(usize::from(self.latch)) {
                    Some(p) => p.read_data(),
                    None => ((data & ctrl) | (0x70 & !ctrl)) & 0x7F,
                };
            }
        };
        ((data & ctrl) | (pins & !ctrl)) & 0x7F
    }

    /// Reads port 2's data register (4-Way Play: nothing is plugged in).
    pub fn read_port2(&self, data: u8, ctrl: u8) -> u8 {
        (data & ctrl | 0x7F & !ctrl) & 0x7F
    }

    /// Serialises the adapter (kind, handshake and pads).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(match self.kind {
            AdapterKind::TeamPlayer => 0,
            AdapterKind::FourWayPlay => 1,
        });
        w.write_u8(self.counter);
        w.write_bool(self.last_tr);
        w.write_u8(self.latch);
        for p in &self.pads {
            p.save_state(w);
        }
    }

    /// Restores the adapter; the kind in the state must match.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let kind = r.read_u8()?;
        let same = matches!(
            (kind, self.kind),
            (0, AdapterKind::TeamPlayer) | (1, AdapterKind::FourWayPlay)
        );
        self.counter = r.read_u8()?;
        self.last_tr = r.read_bool()?;
        self.latch = r.read_u8()?;
        for p in &mut self.pads {
            p.load_state(r)?;
        }
        if same {
            Ok(())
        } else {
            Err(ninrust_core::CoreError::StateMismatch(
                "Four-player adapter mismatch.".to_string(),
            ))
        }
    }
}
