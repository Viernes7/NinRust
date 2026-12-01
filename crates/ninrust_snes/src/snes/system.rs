//! `System` implementation for the SNES.

use ninrust_core::state_format::{StateReader, StateWriter};
use ninrust_core::{
    Button, CoreError, CoreResult, FrameBuffer, InputState, System, SystemInfo, SystemKind,
    decode_state, encode_state,
};

use super::{SAMPLE_RATE, STATE_VERSION, Snes, SnesRegion};
use crate::cpu::Cpu;

/// Core buttons read by the SNES (see [`PAD_MAP`]).
const BUTTONS: [Button; 12] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::B,
    Button::A,
    Button::C,
    Button::Z,
    Button::L,
    Button::R,
    Button::Select,
    Button::Start,
];

/// Core button to SNES `JOY` bit (E1): SNES B <- core B (key Z), A <- A (X),
/// Y <- C (C), X <- Z (D), L <- L (A), R <- R (S). Layout of the 16 bits:
/// B Y Select Start Up Down Left Right A X L R (bit 15 down to 4).
const PAD_MAP: [(Button, u16); 12] = [
    (Button::B, 1 << 15),
    (Button::C, 1 << 14),
    (Button::Select, 1 << 13),
    (Button::Start, 1 << 12),
    (Button::Up, 1 << 11),
    (Button::Down, 1 << 10),
    (Button::Left, 1 << 9),
    (Button::Right, 1 << 8),
    (Button::A, 1 << 7),
    (Button::Z, 1 << 6),
    (Button::L, 1 << 5),
    (Button::R, 1 << 4),
];

fn pad_mask(input: &InputState, player: usize) -> u16 {
    PAD_MAP
        .iter()
        .filter(|(b, _)| input.is_pressed(player, *b))
        .fold(0, |m, (_, bit)| m | bit)
}

impl System for Snes {
    fn info(&self) -> SystemInfo {
        let frame_rate = if self.region.is_pal() {
            50.0070
        } else {
            60.0988
        };
        SystemInfo {
            kind: SystemKind::Snes,
            width: 256,
            height: 224,
            frame_rate,
            sample_rate: SAMPLE_RATE,
            buttons: &BUTTONS,
            max_players: 2,
        }
    }

    fn reset(&mut self) {
        let saved = self.bus.cart.battery_ram().to_vec();
        if let Ok(mut bus) = self.fresh_bus() {
            if !saved.is_empty() {
                // Same cartridge, so the size always matches.
                let _ = bus.cart.load_battery_ram(&saved);
            }
            let mut cpu = Cpu::new();
            cpu.reset(&mut bus);
            self.cpu = cpu;
            self.bus = bus;
        }
    }

    fn run_frame(&mut self, input: &InputState) {
        self.bus
            .io
            .set_joypads([pad_mask(input, 0), pad_mask(input, 1)]);
        self.run_frame_lines();
    }

    fn frame(&self) -> &FrameBuffer {
        self.bus.ppu.frame()
    }

    fn drain_audio(&mut self, out: &mut Vec<i16>) {
        self.bus.apu.drain_audio(out);
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = StateWriter::new();
        w.write_u8(self.region.to_u8());
        self.cpu.save_state(&mut w);
        self.bus.save_state(&mut w);
        encode_state(
            STATE_VERSION,
            SystemKind::Snes,
            self.rom_crc32(),
            &w.into_bytes(),
        )
    }

    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        let (header, payload) = decode_state(data, SystemKind::Snes, self.rom_crc32())?;
        if header.version != STATE_VERSION {
            return Err(CoreError::StateMismatch(
                "Unsupported save state version.".to_string(),
            ));
        }
        let mut r = StateReader::new(payload);
        if SnesRegion::from_u8(r.read_u8()?) != Some(self.region) {
            return Err(CoreError::StateMismatch(
                "This save state was made for another console region.".to_string(),
            ));
        }
        let mut bus = self.fresh_bus()?;
        let mut cpu = Cpu::new();
        cpu.load_state(&mut r)?;
        bus.load_state(&mut r)?;
        self.cpu = cpu;
        self.bus = bus;
        Ok(())
    }

    fn battery_ram(&self) -> Option<&[u8]> {
        let ram = self.bus.cart.battery_ram();
        if ram.is_empty() { None } else { Some(ram) }
    }

    fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        self.bus.cart.load_battery_ram(data)
    }

    fn take_battery_dirty(&mut self) -> bool {
        self.bus.cart.take_dirty()
    }
}
