//! The NES `System` implementation: CPU + bus glued to the frontend contract.

use ninrust_core::{
    Button, CoreError, CoreResult, FrameBuffer, InputState, RomImage, StateReader, StateWriter,
    System, SystemInfo, SystemKind, decode_state, encode_state,
};

use crate::bus::Bus;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;
use crate::region::Region;

/// Output audio sample rate in Hz.
pub const SAMPLE_RATE: u32 = 48_000;
/// CPU cycles in one NTSC frame (rounded up).
pub const FRAME_CYCLES: u64 = 29_781;
/// CPU cycles in one PAL frame (rounded up).
pub const FRAME_CYCLES_PAL: u64 = 33_248;
/// Save-state payload version. Region-independent: a PAL state only appends a
/// small trailer after the version-1 payload, and states load across regions
/// (the machine keeps its own region).
pub const STATE_VERSION: u16 = 1;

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

/// A complete NES: CPU, bus (PPU, APU, cartridge, controllers) and the ROM copy used by reset.
pub struct Nes {
    region: Region,
    cpu: Cpu,
    bus: Bus,
    rom: Box<[u8]>,
    rom_crc32: u32,
}

impl Nes {
    /// Builds an NTSC NES for `rom` and runs the CPU reset sequence.
    ///
    /// The region is never guessed here: the frontend decides it (header, file
    /// name, user override) and calls [`Nes::with_region`].
    pub fn new(rom: &RomImage) -> CoreResult<Self> {
        Self::with_region(rom, Region::Ntsc)
    }

    /// Builds a NES of the given `region` for `rom` and runs the CPU reset sequence.
    pub fn with_region(rom: &RomImage, region: Region) -> CoreResult<Self> {
        if rom.kind() != SystemKind::Nes {
            return Err(CoreError::UnsupportedCartridge(format!(
                "{} cartridges cannot run on a NES.",
                rom.kind().display_name()
            )));
        }
        let (cpu, bus) = Self::build(rom.data(), region)?;
        Ok(Self {
            region,
            cpu,
            bus,
            rom: rom.data().into(),
            rom_crc32: rom.crc32(),
        })
    }

    /// Convenience constructor for tests: builds a ROM image from bytes.
    pub fn new_with_rom_bytes(name: &str, bytes: &[u8]) -> CoreResult<Self> {
        let image = RomImage::new(name, SystemKind::Nes, bytes.to_vec())?;
        Self::new(&image)
    }

    /// The timing region of this machine.
    pub fn region(&self) -> Region {
        self.region
    }

    fn build(rom: &[u8], region: Region) -> CoreResult<(Cpu, Bus)> {
        let mut bus = Bus::with_region(Cartridge::new(rom)?, SAMPLE_RATE, region);
        let mut cpu = Cpu::new();
        cpu.reset(&mut bus);
        Ok((cpu, bus))
    }

    fn blank(&self) -> CoreResult<(Cpu, Bus)> {
        let mut bus = Bus::with_region(Cartridge::new(&self.rom)?, SAMPLE_RATE, self.region);
        let cpu = Cpu::new();
        bus.soft_reset();
        Ok((cpu, bus))
    }

    /// The console reset button: RAM and cartridge state are kept.
    pub fn soft_reset(&mut self) {
        self.bus.soft_reset();
        self.cpu.reset(&mut self.bus);
    }

    /// Reads a byte without side effects (RAM and PRG RAM only).
    pub fn peek(&mut self, addr: u16) -> u8 {
        self.bus.peek(addr)
    }

    /// The bus, for inspection.
    pub fn bus(&self) -> &Bus {
        &self.bus
    }
}

impl System for Nes {
    fn info(&self) -> SystemInfo {
        SystemInfo {
            kind: SystemKind::Nes,
            width: 256,
            height: 240,
            frame_rate: self.region.frame_rate(),
            sample_rate: SAMPLE_RATE,
            buttons: &BUTTONS,
            max_players: 4,
        }
    }

    fn players(&self) -> u8 {
        if self.bus.cart().four_score() { 4 } else { 2 }
    }

    fn reset(&mut self) {
        let saved = self.bus.cart().battery_ram().map(<[u8]>::to_vec);
        if let Ok((cpu, mut bus)) = Self::build(&self.rom, self.region) {
            if let Some(ram) = saved {
                // Same ROM, same RAM size: a failure here only means no RAM to restore.
                let _ = bus.cart_mut().load_battery_ram(&ram);
            }
            self.cpu = cpu;
            self.bus = bus;
        }
    }

    fn run_frame(&mut self, input: &InputState) {
        self.bus.set_input(input);
        let start = self.bus.cycles();
        let frame_cycles = match self.region {
            Region::Ntsc => FRAME_CYCLES,
            Region::Pal => FRAME_CYCLES_PAL,
        };
        loop {
            self.cpu.step(&mut self.bus);
            if self.bus.ppu_mut().take_frame_ready() {
                break;
            }
            if self.bus.cycles().saturating_sub(start) >= 3 * frame_cycles {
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
            STATE_VERSION,
            SystemKind::Nes,
            self.rom_crc32,
            &w.into_bytes(),
        )
    }

    fn load_state(&mut self, data: &[u8]) -> CoreResult<()> {
        let (header, payload) = decode_state(data, SystemKind::Nes, self.rom_crc32)?;
        if header.version != STATE_VERSION {
            return Err(CoreError::StateMismatch(
                "Unsupported save state version.".to_string(),
            ));
        }
        let (mut cpu, mut bus) = self.blank()?;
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
        let cart = self.bus.cart_mut();
        cart.take_ram_dirty() && cart.has_battery()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nes_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<Nes>();
    }
}
