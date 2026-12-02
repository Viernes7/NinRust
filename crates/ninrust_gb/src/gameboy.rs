//! The Game Boy `System` implementation: CPU + bus glued to the frontend contract.

use ninrust_core::{
    Button, CoreError, CoreResult, FrameBuffer, InputState, RomImage, StateReader, StateWriter,
    System, SystemInfo, SystemKind, decode_state, encode_state,
};

use crate::bus::Bus;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;
use crate::model::Model;

/// Output audio sample rate in Hz.
pub const SAMPLE_RATE: u32 = 48_000;
/// M-cycles in one video frame (70224 dots / 4).
pub const FRAME_M_CYCLES: u64 = 17_556;
/// Save-state payload version.
pub const STATE_VERSION: u16 = 1;
/// Save-state payload version for Game Boy Color machines.
pub const CGB_STATE_VERSION: u16 = 2;

const BUTTONS: [Button; 8] = [
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
];

/// A complete Game Boy: CPU, bus (PPU, APU, timer, cartridge) and the ROM copy used by reset.
pub struct GameBoy {
    cpu: Cpu,
    bus: Bus,
    rom: Box<[u8]>,
    rom_crc32: u32,
    kind: SystemKind,
    model: Model,
}

impl GameBoy {
    /// Builds a Game Boy for `rom`; the model follows the CGB flag at 0x143.
    pub fn new(rom: &RomImage) -> CoreResult<Self> {
        match rom.kind() {
            SystemKind::GameBoy | SystemKind::GameBoyColor => {}
            other => {
                return Err(CoreError::UnsupportedCartridge(format!(
                    "{} cartridges cannot run on a Game Boy.",
                    other.display_name()
                )));
            }
        }
        let model = Model::from_cgb_flag(rom.data().get(0x143).copied().unwrap_or(0));
        let kind = Self::kind_of(model);
        let bus = Bus::with_model(Cartridge::new(rom.data())?, SAMPLE_RATE, model);
        Ok(Self {
            cpu: Cpu::for_model(model),
            bus,
            rom: rom.data().into(),
            rom_crc32: rom.crc32(),
            kind,
            model,
        })
    }

    /// Convenience constructor for tests: builds a ROM image from bytes.
    pub fn new_with_rom_bytes(name: &str, bytes: &[u8]) -> CoreResult<Self> {
        let cgb = bytes.get(0x143).is_some_and(|b| b & 0x80 != 0);
        let kind = if cgb {
            SystemKind::GameBoyColor
        } else {
            SystemKind::GameBoy
        };
        let image = RomImage::new(name, kind, bytes.to_vec())?;
        Self::new(&image)
    }

    /// Returns the hardware model being emulated.
    pub fn model(&self) -> Model {
        self.model
    }

    fn kind_of(model: Model) -> SystemKind {
        if model.is_cgb() {
            SystemKind::GameBoyColor
        } else {
            SystemKind::GameBoy
        }
    }

    fn state_version(&self) -> u16 {
        if self.model.is_cgb() {
            CGB_STATE_VERSION
        } else {
            STATE_VERSION
        }
    }

    fn fresh_machine(&self) -> CoreResult<(Cpu, Bus)> {
        let bus = Bus::with_model(Cartridge::new(&self.rom)?, SAMPLE_RATE, self.model);
        Ok((Cpu::for_model(self.model), bus))
    }

    fn lcd_on(&self) -> bool {
        self.bus.ppu().read_register(0xFF40) & 0x80 != 0
    }
}

impl System for GameBoy {
    fn info(&self) -> SystemInfo {
        SystemInfo {
            kind: self.kind,
            width: 160,
            height: 144,
            frame_rate: 4_194_304.0 / 70_224.0,
            sample_rate: SAMPLE_RATE,
            buttons: &BUTTONS,
            max_players: 1,
        }
    }

    fn reset(&mut self) {
        let saved = self.bus.cartridge().battery_ram().map(<[u8]>::to_vec);
        if let Ok((cpu, mut bus)) = self.fresh_machine() {
            if let Some(ram) = saved {
                // Same ROM, same RAM size: a failure here only means no RAM to restore.
                let _ = bus.cartridge_mut().load_battery_ram(&ram);
            }
            self.cpu = cpu;
            self.bus = bus;
        }
    }

    fn run_frame(&mut self, input: &InputState) {
        self.bus.set_input(input);
        self.bus.cartridge_mut().set_tilt(input);
        let start = self.bus.video_cycles();
        loop {
            self.cpu.step(&mut self.bus);
            if self.bus.ppu_mut().take_frame_ready() {
                break;
            }
            let elapsed = self.bus.video_cycles().saturating_sub(start);
            if elapsed >= 2 * FRAME_M_CYCLES || (elapsed >= FRAME_M_CYCLES && !self.lcd_on()) {
                break;
            }
        }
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
            self.state_version(),
            self.kind,
            self.rom_crc32,
            &w.into_bytes(),
        )
    }

    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        let (header, payload) = decode_state(data, self.kind, self.rom_crc32)?;
        if header.version != self.state_version() {
            return Err(CoreError::StateMismatch(
                "Unsupported save state version.".to_string(),
            ));
        }
        let (mut cpu, mut bus) = self.fresh_machine()?;
        let mut r = StateReader::new(payload);
        cpu.load_state(&mut r)?;
        bus.load_state(&mut r)?;
        self.cpu = cpu;
        self.bus = bus;
        Ok(())
    }

    fn battery_ram(&self) -> Option<&[u8]> {
        self.bus.cartridge().battery_ram()
    }

    fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        self.bus.cartridge_mut().load_battery_ram(data)
    }

    fn take_battery_dirty(&mut self) -> bool {
        let cartridge = self.bus.cartridge_mut();
        cartridge.take_ram_dirty() && cartridge.has_battery()
    }

    fn drain_serial(&mut self, out: &mut Vec<u8>) {
        self.bus.drain_serial(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_boy_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<GameBoy>();
    }
}
