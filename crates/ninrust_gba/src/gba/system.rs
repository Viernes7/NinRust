//! `System` implementation for the GBA.

use ninrust_core::{
    Button, CoreError, CoreResult, FrameBuffer, InputState, StateReader, StateWriter, System,
    SystemInfo, SystemKind, decode_state, encode_state,
};

use super::{FRAME_CYCLES, Gba, SAMPLE_RATE, STATE_VERSION};
use crate::cpu::Cpu;

const BUTTONS: [Button; 10] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::A,
    Button::B,
    Button::L,
    Button::R,
    Button::Select,
    Button::Start,
];

/// KEYINPUT bit order: A, B, Select, Start, Right, Left, Up, Down, R, L.
const KEY_ORDER: [Button; 10] = [
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
    Button::Right,
    Button::Left,
    Button::Up,
    Button::Down,
    Button::R,
    Button::L,
];

fn keypad_mask(input: &InputState) -> u16 {
    KEY_ORDER
        .iter()
        .enumerate()
        .filter(|(_, b)| input.is_pressed(0, **b))
        .fold(0, |m, (i, _)| m | 1 << i)
}

impl System for Gba {
    fn info(&self) -> SystemInfo {
        SystemInfo {
            kind: SystemKind::GameBoyAdvance,
            width: 240,
            height: 160,
            frame_rate: 16_777_216.0 / FRAME_CYCLES as f64,
            sample_rate: SAMPLE_RATE,
            buttons: &BUTTONS,
            max_players: 1,
        }
    }

    fn reset(&mut self) {
        let saved = self.bus.cart().battery_ram().map(<[u8]>::to_vec);
        if let Ok((cpu, mut bus)) = Self::build(&self.rom) {
            if let Some(ram) = saved {
                // Same ROM, same save size: a failure only means nothing to restore.
                let _ = bus.cart_mut().load_battery_ram(&ram);
            }
            self.cpu = cpu;
            self.bus = bus;
        }
    }

    fn run_frame(&mut self, input: &InputState) {
        self.bus.set_keys(keypad_mask(input));
        self.run_until_frame();
    }

    fn frame(&self) -> &FrameBuffer {
        self.bus.ppu().frame()
    }

    fn drain_audio(&mut self, out: &mut Vec<i16>) {
        self.bus.apu_mut().drain_samples(out);
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = StateWriter::new();
        self.cpu.save_state(&mut w);
        self.bus.save_state(&mut w);
        encode_state(
            STATE_VERSION,
            SystemKind::GameBoyAdvance,
            self.rom_crc32,
            &w.into_bytes(),
        )
    }

    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        let (header, payload) = decode_state(data, SystemKind::GameBoyAdvance, self.rom_crc32)?;
        if header.version != STATE_VERSION {
            return Err(CoreError::StateMismatch(
                "Unsupported save state version.".to_string(),
            ));
        }
        let mut bus = Self::blank_bus(&self.rom)?;
        let mut cpu = Cpu::new();
        let mut r = StateReader::new(payload);
        cpu.load_state(&mut r)?;
        bus.load_state(&mut r)?;
        self.cpu = cpu;
        self.bus = bus;
        Ok(())
    }

    fn battery_ram(&self) -> Option<&[u8]> {
        self.bus.cart().battery_ram()
    }

    fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        self.bus.cart_mut().load_battery_ram(data)
    }

    fn take_battery_dirty(&mut self) -> bool {
        self.bus.cart_mut().take_dirty()
    }
}
