//! MBC7 (Kirby Tilt 'n' Tumble): 7-bit ROM banking, a 2-axis accelerometer
//! and a 93LC56 EEPROM, all behind a double RAM-enable gate at A000-AFFF.

use super::eeprom::Eeprom;
use ninrust_core::error::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{Button, InputState};

/// Accelerometer value with no tilt.
pub const ACCEL_CENTER: u16 = 0x81D0;
/// Value of both axes after the latch is cleared.
const ACCEL_CLEARED: u16 = 0x8000;
/// Maximum deviation from the centre.
pub const TILT_MAX: i16 = 0xC0;
/// Tilt change per frame while moving towards the target.
const TILT_STEP: i16 = 0x08;
/// Frames the jump pulse lasts.
pub const PULSE_FRAMES: u8 = 2;
/// Y-axis offset from the centre during the jump pulse.
pub const PULSE_VALUE: i16 = 0xC0;

/// MBC7 register, accelerometer and EEPROM state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mbc7 {
    rom_bank: u8,
    key1: bool,
    key2: bool,
    latched: bool,
    accel_x: u16,
    accel_y: u16,
    tilt_x: i16,
    tilt_y: i16,
    z_held: bool,
    pulse_left: u8,
    last_port: u8,
    eeprom: Eeprom,
}

impl Default for Mbc7 {
    fn default() -> Self {
        Self::new()
    }
}

impl Mbc7 {
    /// Creates the mapper: ROM bank 1, I/O disabled, erased EEPROM.
    pub fn new() -> Self {
        Self {
            rom_bank: 1,
            key1: false,
            key2: false,
            latched: false,
            accel_x: ACCEL_CLEARED,
            accel_y: ACCEL_CLEARED,
            tilt_x: 0,
            tilt_y: 0,
            z_held: false,
            pulse_left: 0,
            last_port: 0,
            eeprom: Eeprom::new(),
        }
    }

    /// Physical ROM offset for `addr`.
    pub fn rom_offset(&self, addr: u16) -> usize {
        let bank = if addr < 0x4000 {
            0
        } else {
            usize::from(self.rom_bank)
        };
        bank * 0x4000 + usize::from(addr & 0x3FFF)
    }

    /// Whether both enable keys are set.
    pub fn ram_enabled(&self) -> bool {
        self.key1 && self.key2
    }

    /// Handles a write to 0x0000-0x7FFF.
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.key1 = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => self.rom_bank = value & 0x7F,
            0x4000..=0x5FFF => self.key2 = value == 0x40,
            _ => {}
        }
    }

    /// Reads A000-BFFF; always handled (never falls through to RAM).
    pub fn io_read(&self, addr: u16) -> Option<u8> {
        if !self.ram_enabled() || addr >= 0xB000 {
            return Some(0xFF);
        }
        Some(match (addr >> 4) & 0xF {
            2 => self.accel_x.to_le_bytes()[0],
            3 => self.accel_x.to_le_bytes()[1],
            4 => self.accel_y.to_le_bytes()[0],
            5 => self.accel_y.to_le_bytes()[1],
            6 => 0x00,
            8 => (self.last_port & 0xFE) | u8::from(self.eeprom.do_bit()),
            _ => 0xFF,
        })
    }

    /// Writes A000-BFFF; always consumed.
    pub fn io_write(&mut self, addr: u16, value: u8) -> bool {
        if !self.ram_enabled() || addr >= 0xB000 {
            return true;
        }
        match (addr >> 4) & 0xF {
            0 if value == 0x55 => {
                self.accel_x = ACCEL_CLEARED;
                self.accel_y = ACCEL_CLEARED;
                self.latched = false;
            }
            1 if value == 0xAA && !self.latched => {
                self.latched = true;
                self.accel_x = Self::axis_value(self.effective_tilt(true));
                self.accel_y = Self::axis_value(self.effective_tilt(false));
            }
            8 => {
                self.last_port = value;
                self.eeprom.write_port(value);
            }
            _ => {}
        }
        true
    }

    /// Tilt of an axis as the game sees it: the held tilt, or the jump pulse
    /// on the Y axis.
    fn effective_tilt(&self, x_axis: bool) -> i16 {
        if x_axis {
            self.tilt_x
        } else if self.pulse_left > 0 {
            PULSE_VALUE
        } else {
            self.tilt_y
        }
    }

    fn axis_value(tilt: i16) -> u16 {
        ACCEL_CENTER.wrapping_add_signed(tilt)
    }

    /// Updates the tilt from player 1's X (up), Y (down), L (left), R (right)
    /// buttons; call once per frame.
    ///
    /// Console direction to accelerometer value (centre `0x81D0`):
    /// - tilt right (`R`): X axis `0x81D0 - 0xC0`
    /// - tilt left (`L`): X axis `0x81D0 + 0xC0`
    /// - tilt up/forward (`X`): Y axis `0x81D0 + 0xC0`
    /// - tilt down/back (`Y`): Y axis `0x81D0 - 0xC0`
    /// - tilt jump (`Z`, on the press edge only): Y axis `0x81D0 + 0xC0` with no
    ///   ramp for 2 frames, then back to the held tilt. Chosen by testing the
    ///   game: any Y step (either sign, `0x40` to `0x300`, 1 to 8 frames) makes
    ///   Kirby jump, while the X axis never does; the smallest reliable pulse
    ///   that keeps the game's own up direction (`+`) and lasts two latch
    ///   windows was kept. Kirby wobbles at most 2 px sideways.
    pub fn set_tilt(&mut self, input: &InputState) {
        let held = |b| input.is_pressed(0, b);
        let target = |plus: bool, minus: bool| match (plus, minus) {
            (true, false) => TILT_MAX,
            (false, true) => -TILT_MAX,
            _ => 0,
        };
        self.tilt_x = Self::approach(self.tilt_x, target(held(Button::L), held(Button::R)));
        self.tilt_y = Self::approach(self.tilt_y, target(held(Button::X), held(Button::Y)));
        let z = held(Button::Z);
        if z && !self.z_held {
            self.pulse_left = PULSE_FRAMES;
        } else {
            self.pulse_left = self.pulse_left.saturating_sub(1);
        }
        self.z_held = z;
    }

    fn approach(current: i16, target: i16) -> i16 {
        if current < target {
            current.saturating_add(TILT_STEP).min(target)
        } else {
            current.saturating_sub(TILT_STEP).max(target)
        }
    }

    /// EEPROM contents (battery data).
    pub fn eeprom_bytes(&self) -> &[u8] {
        self.eeprom.bytes()
    }

    /// Loads the EEPROM contents; must be 256 bytes.
    pub fn load_eeprom(&mut self, data: &[u8]) -> CoreResult<()> {
        self.eeprom.load(data)
    }

    /// Returns and clears the "EEPROM written" flag.
    pub fn take_dirty(&mut self) -> bool {
        self.eeprom.take_dirty()
    }

    /// Serialises the registers, accelerometer and EEPROM.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u8(self.rom_bank);
        w.write_bool(self.key1);
        w.write_bool(self.key2);
        // Bit 0 latched, bit 1 Z held, bits 2-5 pulse frames left; older
        // states only wrote 0 or 1 here.
        w.write_u8(
            u8::from(self.latched) | u8::from(self.z_held) << 1 | (self.pulse_left & 0x0F) << 2,
        );
        w.write_u16(self.accel_x);
        w.write_u16(self.accel_y);
        w.write_i16(self.tilt_x);
        w.write_i16(self.tilt_y);
        w.write_u8(self.last_port);
        self.eeprom.save_state(w);
    }

    /// Restores the registers, accelerometer and EEPROM.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.rom_bank = r.read_u8()? & 0x7F;
        self.key1 = r.read_bool()?;
        self.key2 = r.read_bool()?;
        let flags = r.read_u8()?;
        self.latched = flags & 1 != 0;
        self.z_held = flags & 2 != 0;
        self.pulse_left = (flags >> 2) & 0x0F;
        self.accel_x = r.read_u16()?;
        self.accel_y = r.read_u16()?;
        self.tilt_x = r.read_i16()?.clamp(-TILT_MAX, TILT_MAX);
        self.tilt_y = r.read_i16()?.clamp(-TILT_MAX, TILT_MAX);
        self.last_port = r.read_u8()?;
        self.eeprom.load_state(r)
    }
}
