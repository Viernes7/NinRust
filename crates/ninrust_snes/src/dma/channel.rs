//! One DMA channel: registers `$43x0-$43xF` and the transfer patterns.

use super::DmaBus;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// B-bus register offsets per transfer mode (modes 6 and 7 mirror 2 and 3).
pub(super) fn pattern(mode: u8) -> &'static [u8] {
    match mode & 7 {
        0 => &[0],
        1 => &[0, 1],
        2 | 6 => &[0, 0],
        3 | 7 => &[0, 0, 1, 1],
        4 => &[0, 1, 2, 3],
        _ => &[0, 1, 0, 1],
    }
}

/// Registers and HDMA run-time state of one channel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Channel {
    /// `$43x0`: direction, indirect flag, A-bus step, mode.
    pub ctrl: u8,
    /// `$43x1`: B-bus register (`$21xx` low byte).
    pub bbad: u8,
    /// `$43x2-3`: A-bus address.
    pub a1t: u16,
    /// `$43x4`: A-bus bank.
    pub a1b: u8,
    /// `$43x5-6`: byte count (DMA) or indirect address (HDMA).
    pub das: u16,
    /// `$43x7`: indirect HDMA bank.
    pub dasb: u8,
    /// `$43x8-9`: current HDMA table address.
    pub a2a: u16,
    /// `$43xA`: HDMA line counter (bit 7 = repeat).
    pub nltr: u8,
    /// `$43xB` and `$43xF`: freely readable/writable.
    pub free: [u8; 2],
    /// HDMA: channel still running this frame.
    pub hdma_active: bool,
    /// HDMA: data is transferred on the current line.
    pub do_transfer: bool,
}

impl Channel {
    /// Transfer pattern for this channel's mode.
    pub fn pattern(&self) -> &'static [u8] {
        pattern(self.ctrl & 7)
    }

    /// True when the transfer direction is B-bus to A-bus.
    pub fn b_to_a(&self) -> bool {
        self.ctrl & 0x80 != 0
    }

    /// True when HDMA uses indirect addressing.
    pub fn indirect(&self) -> bool {
        self.ctrl & 0x40 != 0
    }

    /// Moves one byte between the buses at A-bus address `a` and B register `b`.
    pub fn transfer(&self, bus: &mut dyn DmaBus, a: u32, b: u8) {
        if self.b_to_a() {
            let v = bus.read_b(b);
            bus.write_a(a, v);
        } else {
            let v = bus.read_a(a);
            bus.write_b(b, v);
        }
    }

    /// Reads register `r` (0-15).
    pub fn read(&self, r: u8) -> u8 {
        match r {
            0 => self.ctrl,
            1 => self.bbad,
            2 => self.a1t as u8,
            3 => (self.a1t >> 8) as u8,
            4 => self.a1b,
            5 => self.das as u8,
            6 => (self.das >> 8) as u8,
            7 => self.dasb,
            8 => self.a2a as u8,
            9 => (self.a2a >> 8) as u8,
            10 => self.nltr,
            11 => self.free[0],
            15 => self.free[1],
            _ => 0xFF,
        }
    }

    /// Writes register `r` (0-15).
    pub fn write(&mut self, r: u8, v: u8) {
        let set_lo = |x: u16| (x & 0xFF00) | u16::from(v);
        let set_hi = |x: u16| (x & 0x00FF) | (u16::from(v) << 8);
        match r {
            0 => self.ctrl = v,
            1 => self.bbad = v,
            2 => self.a1t = set_lo(self.a1t),
            3 => self.a1t = set_hi(self.a1t),
            4 => self.a1b = v,
            5 => self.das = set_lo(self.das),
            6 => self.das = set_hi(self.das),
            7 => self.dasb = v,
            8 => self.a2a = set_lo(self.a2a),
            9 => self.a2a = set_hi(self.a2a),
            10 => self.nltr = v,
            11 => self.free[0] = v,
            15 => self.free[1] = v,
            _ => {}
        }
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.write_bytes(&[self.ctrl, self.bbad, self.a1b, self.dasb, self.nltr]);
        w.write_bytes(&self.free);
        w.write_u16(self.a1t);
        w.write_u16(self.das);
        w.write_u16(self.a2a);
        w.write_bool(self.hdma_active);
        w.write_bool(self.do_transfer);
    }

    pub fn load(&mut self, r: &mut StateReader) -> CoreResult<()> {
        let b = r.read_bytes(7)?;
        self.ctrl = b[0];
        self.bbad = b[1];
        self.a1b = b[2];
        self.dasb = b[3];
        self.nltr = b[4];
        self.free = [b[5], b[6]];
        self.a1t = r.read_u16()?;
        self.das = r.read_u16()?;
        self.a2a = r.read_u16()?;
        self.hdma_active = r.read_bool()?;
        self.do_transfer = r.read_bool()?;
        Ok(())
    }
}
