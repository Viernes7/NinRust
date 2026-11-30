//! A single FM operator: registers, phase accumulator and sine/envelope output.

use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{CoreError, CoreResult};

use super::tables::{EXP, LOG_SIN};

/// Envelope generator phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EgState {
    /// Rising towards full volume.
    Attack,
    /// First decay down to the sustain level.
    Decay1,
    /// Second decay (sustain).
    Decay2,
    /// Release after key off.
    Release,
}

impl EgState {
    fn to_u8(self) -> u8 {
        match self {
            EgState::Attack => 0,
            EgState::Decay1 => 1,
            EgState::Decay2 => 2,
            EgState::Release => 3,
        }
    }

    fn from_u8(v: u8) -> CoreResult<Self> {
        match v {
            0 => Ok(EgState::Attack),
            1 => Ok(EgState::Decay1),
            2 => Ok(EgState::Decay2),
            3 => Ok(EgState::Release),
            _ => Err(CoreError::StateCorrupted(
                "Bad YM2612 envelope state.".to_string(),
            )),
        }
    }
}

/// Per-operator register values.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpRegs {
    pub(super) dt: u8,
    pub(super) mul: u8,
    pub(super) tl: u8,
    pub(super) rs: u8,
    pub(super) ar: u8,
    pub(super) am: bool,
    pub(super) d1r: u8,
    pub(super) d2r: u8,
    pub(super) sl: u8,
    pub(super) rr: u8,
    pub(super) ssg: u8,
}

/// One FM operator.
#[derive(Clone, Debug)]
pub struct Operator {
    pub(super) regs: OpRegs,
    /// 20-bit phase accumulator.
    pub(super) phase: u32,
    /// 10-bit envelope attenuation (0 = loudest).
    pub(super) env: u16,
    pub(super) state: EgState,
    /// Effective key state (register key or CSM).
    pub(super) key: bool,
    /// Key state requested through register `$28`.
    pub(super) key_req: bool,
    pub(super) ssg_inv: bool,
    pub(super) ssg_held: bool,
}

impl Operator {
    pub(super) fn new() -> Self {
        Self {
            regs: OpRegs::default(),
            phase: 0,
            env: 1023,
            state: EgState::Release,
            key: false,
            key_req: false,
            ssg_inv: false,
            ssg_held: false,
        }
    }

    /// Applies a key on/off transition.
    pub(super) fn set_key(&mut self, on: bool) {
        if on && !self.key {
            self.key = true;
            self.phase = 0;
            self.state = EgState::Attack;
            self.ssg_inv = false;
            self.ssg_held = false;
        } else if !on && self.key {
            self.key = false;
            self.state = EgState::Release;
        }
    }

    /// Advances the phase accumulator.
    pub(super) fn advance(&mut self, inc: u32) {
        self.phase = self.phase.wrapping_add(inc) & 0xF_FFFF;
    }

    /// Total attenuation (envelope + TL + LFO tremolo), 10 bits.
    fn attenuation(&self, am: u32) -> u32 {
        let mut env = u32::from(self.env);
        if self.regs.ssg & 8 != 0 && self.ssg_inv != (self.regs.ssg & 4 != 0) {
            env = 0x200u32.wrapping_sub(env) & 0x3FF;
        }
        (env + (u32::from(self.regs.tl) << 3) + am).min(1023)
    }

    /// Signed 14-bit operator output for a phase modulation of `modulation`
    /// (in 10-bit phase units) and `am` units of tremolo attenuation.
    pub(super) fn output(&self, modulation: i32, am: u32) -> i32 {
        let ph = (((self.phase >> 10) as i32).wrapping_add(modulation)) & 0x3FF;
        let mut idx = (ph & 0xFF) as usize;
        if ph & 0x100 != 0 {
            idx ^= 0xFF;
        }
        let sum = u32::from(LOG_SIN[idx]) + (self.attenuation(am) << 2);
        let shift = sum >> 8;
        if shift >= 13 {
            return 0;
        }
        let mant = i32::from(EXP[(sum & 0xFF) as usize] | 0x400) << 2;
        let mag = mant >> shift;
        if ph & 0x200 != 0 { -mag } else { mag }
    }

    pub(super) fn save_state(&self, w: &mut StateWriter) {
        let r = &self.regs;
        for v in [
            r.dt,
            r.mul,
            r.tl,
            r.rs,
            r.ar,
            u8::from(r.am),
            r.d1r,
            r.d2r,
            r.sl,
            r.rr,
            r.ssg,
        ] {
            w.write_u8(v);
        }
        w.write_u32(self.phase);
        w.write_u16(self.env);
        w.write_u8(self.state.to_u8());
        w.write_bool(self.key);
        w.write_bool(self.key_req);
        w.write_bool(self.ssg_inv);
        w.write_bool(self.ssg_held);
    }

    pub(super) fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.regs.dt = r.read_u8()?;
        self.regs.mul = r.read_u8()?;
        self.regs.tl = r.read_u8()?;
        self.regs.rs = r.read_u8()? & 3;
        self.regs.ar = r.read_u8()?;
        self.regs.am = r.read_u8()? != 0;
        self.regs.d1r = r.read_u8()?;
        self.regs.d2r = r.read_u8()?;
        self.regs.sl = r.read_u8()?;
        self.regs.rr = r.read_u8()?;
        self.regs.ssg = r.read_u8()?;
        self.phase = r.read_u32()? & 0xF_FFFF;
        self.env = r.read_u16()?.min(1023);
        self.state = EgState::from_u8(r.read_u8()?)?;
        self.key = r.read_bool()?;
        self.key_req = r.read_bool()?;
        self.ssg_inv = r.read_bool()?;
        self.ssg_held = r.read_bool()?;
        Ok(())
    }
}
