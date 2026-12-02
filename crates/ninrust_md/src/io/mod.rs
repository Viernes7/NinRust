//! I/O area (0xA10000-0xA1001F): version register and controller ports.

mod justifier;
mod multipad;
mod multipad_db;
mod pad;
#[cfg(test)]
mod tests_io;
#[cfg(test)]
mod tests_justifier;
#[cfg(test)]
mod tests_multipad;

pub use justifier::{JUSTIFIER_PRODUCTS, JUSTIFIER_TITLE, Justifier, is_justifier_game};
pub use multipad::{AdapterKind, Multipad};
pub use multipad_db::{FOUR_WAY_PRODUCTS, adapter_for};
pub use pad::{Pad, SIX_BUTTON_TIMEOUT_CYCLES, button};

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Controller ports and the version register.
///
/// Button masks use the bits in [`button`] (1 = pressed): 0 Up, 1 Down,
/// 2 Left, 3 Right, 4 B, 5 C, 6 A, 7 Start, 8 X, 9 Y, 10 Z, 11 Mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Io {
    version: u8,
    pads: [Pad; 3],
    /// Light gun on port 2 (index 1), when the game uses one.
    justifier: Option<Justifier>,
    /// Four-player adapter on port 1, when the game uses one.
    multipad: Option<Multipad>,
}

impl Io {
    /// Creates the I/O block. `overseas` sets version bit 7, `pal` bit 6;
    /// port 1 is a six-button pad when `six_button` is true.
    pub fn new(pal: bool, overseas: bool, six_button: bool) -> Self {
        // Bit 5 set = no expansion unit; version number 0 (no TMSS).
        let version = (u8::from(overseas) << 7) | (u8::from(pal) << 6) | 0x20;
        Self {
            version,
            pads: [Pad::new(six_button), Pad::new(false), Pad::new(false)],
            justifier: None,
            multipad: None,
        }
    }

    /// Sets the pressed buttons of port 0 or 1 (other ports are ignored).
    /// With a four-player adapter ports 2 and 3 are the extra pads.
    pub fn set_buttons(&mut self, port: usize, mask: u16) {
        if port < 2 {
            self.pads[port].buttons = mask;
        }
        if let Some(m) = &mut self.multipad {
            m.set_buttons(port, mask);
        }
    }

    /// Plugs a four-player adapter into port 1 (no-op if already present).
    pub fn attach_multipad(&mut self, kind: AdapterKind) {
        if self.multipad.is_none() {
            self.multipad = Some(Multipad::new(kind));
        }
    }

    /// The four-player adapter, if connected.
    pub fn multipad(&self) -> Option<&Multipad> {
        self.multipad.as_ref()
    }

    /// Serialises the adapter; writes nothing when there is none, so games
    /// without one keep the exact previous format.
    pub fn save_multipad_state(&self, w: &mut StateWriter) {
        if let Some(m) = &self.multipad {
            m.save_state(w);
        }
    }

    /// Restores the adapter if the state carries one (older states do not).
    pub fn load_multipad_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        match &mut self.multipad {
            Some(m) if r.remaining() > 0 => m.load_state(r),
            _ => Ok(()),
        }
    }

    /// Connects a blue Justifier to port 2.
    pub fn attach_justifier(&mut self) {
        self.justifier = Some(Justifier::new());
    }

    /// The light gun on port 2, if connected.
    pub fn justifier(&self) -> Option<&Justifier> {
        self.justifier.as_ref()
    }

    /// Mutable light gun on port 2, if connected.
    pub fn justifier_mut(&mut self) -> Option<&mut Justifier> {
        self.justifier.as_mut()
    }

    /// True when the game currently selects the blue gun through TR.
    pub fn blue_gun_selected(&self) -> bool {
        let p = &self.pads[1];
        Justifier::blue_selected(p.data, p.read_ctrl())
    }

    fn read_justifier(&self) -> u8 {
        let p = &self.pads[1];
        self.justifier
            .map_or(0, |j| j.read_data(p.data, p.read_ctrl()))
    }

    /// Serialises the light gun (state version 2 trailer).
    pub fn save_gun_state(&self, w: &mut StateWriter) {
        w.write_bool(self.justifier.is_some());
        self.justifier.unwrap_or_default().save_state(w);
    }

    /// Restores the light gun (state version 2 trailer).
    pub fn load_gun_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let present = r.read_bool()?;
        let mut gun = Justifier::new();
        gun.load_state(r)?;
        if present && self.justifier.is_some() {
            self.justifier = Some(gun);
        }
        Ok(())
    }

    fn read_multipad(&self, port: usize) -> u8 {
        let p = &self.pads[port];
        self.multipad.as_ref().map_or(0, |m| {
            if port == 0 {
                m.read_port1(p.data, p.read_ctrl())
            } else {
                m.read_port2(p.data, p.read_ctrl())
            }
        })
    }

    /// Reads a byte at offset 0..=0x1F inside the I/O area.
    pub fn read(&self, offset: u32) -> u8 {
        match offset & 0x1F {
            0x01 => self.version,
            0x03 if self.multipad.is_some() => self.read_multipad(0),
            0x05 if self
                .multipad
                .as_ref()
                .is_some_and(|m| m.kind() == AdapterKind::FourWayPlay) =>
            {
                self.read_multipad(1)
            }
            0x05 if self.justifier.is_some() => self.read_justifier(),
            o @ (0x03 | 0x05 | 0x07) => self.pads[(o as usize - 3) / 2].read_data(),
            o @ (0x09 | 0x0B | 0x0D) => self.pads[(o as usize - 9) / 2].read_ctrl(),
            _ => 0,
        }
    }

    /// Writes a byte at offset 0..=0x1F inside the I/O area.
    pub fn write(&mut self, offset: u32, value: u8) {
        match offset & 0x1F {
            o @ (0x03 | 0x05 | 0x07) => self.pads[(o as usize - 3) / 2].write_data(value),
            o @ (0x09 | 0x0B | 0x0D) => self.pads[(o as usize - 9) / 2].write_ctrl(value),
            _ => return,
        }
        self.sync_multipad();
    }

    fn sync_multipad(&mut self) {
        if let Some(m) = &mut self.multipad {
            let (a, b) = (&self.pads[0], &self.pads[1]);
            m.write_port1(a.data, a.read_ctrl());
            m.write_port2(b.data, b.read_ctrl());
        }
    }

    /// True when TH interrupts are enabled on the port (control bit 7).
    pub fn th_interrupt_enabled(&self, port: usize) -> bool {
        self.pads
            .get(port)
            .is_some_and(|p| p.read_ctrl() & 0x80 != 0)
    }

    /// Advances the six-button timeouts by 68000 cycles.
    pub fn tick(&mut self, m68k_cycles: u32) {
        for p in &mut self.pads {
            p.tick(m68k_cycles);
        }
    }

    /// Serialises the I/O block.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.version);
        for p in &self.pads {
            p.save_state(w);
        }
    }

    /// Restores the I/O block.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.version = r.read_u8()?;
        for p in &mut self.pads {
            p.load_state(r)?;
        }
        Ok(())
    }
}
