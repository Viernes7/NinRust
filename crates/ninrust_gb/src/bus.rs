//! System bus: memory map, I/O registers and per-M-cycle component stepping.

use ninrust_core::{CoreResult, InputState, StateReader, StateWriter};

use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::cpu::CpuBus;
use crate::dma::OamDma;
use crate::interrupts;
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::state::read_blob_exact;
use crate::timer::Timer;

const WRAM_SIZE: usize = 0x2000;
const HRAM_SIZE: usize = 0x7F;

/// The Game Boy system bus; owns every component except the CPU.
#[derive(Debug, Clone)]
pub struct Bus {
    cartridge: Cartridge,
    wram: Vec<u8>,
    hram: Vec<u8>,
    ppu: Ppu,
    apu: Apu,
    timer: Timer,
    serial: Serial,
    joypad: Joypad,
    dma: OamDma,
    if_: u8,
    ie: u8,
    cycles: u64,
}

impl Bus {
    /// Creates a bus in the post-boot DMG state, producing audio at `sample_rate`.
    pub fn new(cartridge: Cartridge, sample_rate: u32) -> Self {
        Self {
            cartridge,
            wram: vec![0; WRAM_SIZE],
            hram: vec![0; HRAM_SIZE],
            ppu: Ppu::new(),
            apu: Apu::new(sample_rate),
            timer: Timer::new(),
            serial: Serial::new(),
            joypad: Joypad::new(),
            dma: OamDma::new(),
            if_: 0x01,
            ie: 0x00,
            cycles: 0,
        }
    }

    /// Advances every component by one M-cycle.
    fn step_components(&mut self) {
        let t = self.timer.tick();
        if t.irq {
            self.if_ |= interrupts::TIMER;
        }
        if t.div_apu_event {
            self.apu.div_event();
        }
        if self.serial.tick() {
            self.if_ |= interrupts::SERIAL;
        }
        if let Some((index, src)) = self.dma.step() {
            let byte = self.raw_read(src);
            self.ppu.write_oam_dma(index, byte);
        }
        self.if_ |= self.ppu.tick() & interrupts::ALL;
        self.apu.tick();
        self.cycles = self.cycles.wrapping_add(1);
    }

    fn wram_index(addr: u16) -> usize {
        usize::from(addr & 0x1FFF)
    }

    /// Side-effect free read ignoring DMA blocking.
    fn raw_read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF => self.cartridge.read_rom(addr),
            0x8000..=0x9FFF => self.ppu.read_vram(addr),
            0xA000..=0xBFFF => self.cartridge.read_ram(addr),
            0xC000..=0xFDFF => self
                .wram
                .get(Self::wram_index(addr))
                .copied()
                .unwrap_or(0xFF),
            0xFE00..=0xFE9F => self.ppu.read_oam(addr),
            0xFEA0..=0xFEFF => 0x00,
            0xFF00 => self.joypad.read(),
            0xFF01..=0xFF02 => self.serial.read(addr),
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF0F => 0xE0 | self.if_,
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF46 => self.dma.read(),
            0xFF40..=0xFF4B => self.ppu.read_register(addr),
            0xFF80..=0xFFFE => self
                .hram
                .get(usize::from(addr - 0xFF80))
                .copied()
                .unwrap_or(0xFF),
            0xFFFF => self.ie,
            _ => 0xFF,
        }
    }

    fn raw_write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x7FFF => self.cartridge.write_rom(addr, value),
            0x8000..=0x9FFF => self.ppu.write_vram(addr, value),
            0xA000..=0xBFFF => self.cartridge.write_ram(addr, value),
            0xC000..=0xFDFF => {
                if let Some(b) = self.wram.get_mut(Self::wram_index(addr)) {
                    *b = value;
                }
            }
            0xFE00..=0xFE9F => self.ppu.write_oam(addr, value),
            0xFF00 => {
                if self.joypad.write(value) {
                    self.if_ |= interrupts::JOYPAD;
                }
            }
            0xFF01..=0xFF02 => self.serial.write(addr, value),
            0xFF04..=0xFF07 => self.timer.write(addr, value),
            0xFF0F => self.if_ = value & interrupts::ALL,
            0xFF10..=0xFF3F => self.apu.write(addr, value),
            0xFF46 => self.dma.write(value),
            0xFF40..=0xFF4B => self.ppu.write_register(addr, value),
            0xFF80..=0xFFFE => {
                if let Some(b) = self.hram.get_mut(usize::from(addr - 0xFF80)) {
                    *b = value;
                }
            }
            0xFFFF => self.ie = value,
            _ => {}
        }
    }

    /// Reads without side effects or cycles (debugging); ignores DMA blocking.
    pub fn peek(&self, addr: u16) -> u8 {
        self.raw_read(addr)
    }

    /// Latches the joypad state of player 0.
    pub fn set_input(&mut self, input: &InputState) {
        if self.joypad.set_input(input) {
            self.if_ |= interrupts::JOYPAD;
        }
    }

    /// Moves bytes sent over the serial port into `out`.
    pub fn drain_serial(&mut self, out: &mut Vec<u8>) {
        self.serial.drain_output(out);
    }

    /// Total M-cycles elapsed.
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// The PPU.
    pub fn ppu(&self) -> &Ppu {
        &self.ppu
    }

    /// The PPU, mutably.
    pub fn ppu_mut(&mut self) -> &mut Ppu {
        &mut self.ppu
    }

    /// The APU, mutably.
    pub fn apu_mut(&mut self) -> &mut Apu {
        &mut self.apu
    }

    /// The cartridge.
    pub fn cartridge(&self) -> &Cartridge {
        &self.cartridge
    }

    /// The cartridge, mutably.
    pub fn cartridge_mut(&mut self) -> &mut Cartridge {
        &mut self.cartridge
    }

    /// Serializes every component plus WRAM, HRAM, IF, IE and the cycle count.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.cartridge.save_state(w);
        w.write_blob(&self.wram);
        w.write_blob(&self.hram);
        self.ppu.save_state(w);
        self.apu.save_state(w);
        self.timer.save_state(w);
        self.serial.save_state(w);
        self.joypad.save_state(w);
        self.dma.save_state(w);
        w.write_u8(self.if_);
        w.write_u8(self.ie);
        w.write_u64(self.cycles);
    }

    /// Restores the state written by [`Bus::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.cartridge.load_state(r)?;
        read_blob_exact(r, &mut self.wram)?;
        read_blob_exact(r, &mut self.hram)?;
        self.ppu.load_state(r)?;
        self.apu.load_state(r)?;
        self.timer.load_state(r)?;
        self.serial.load_state(r)?;
        self.joypad.load_state(r)?;
        self.dma.load_state(r)?;
        self.if_ = r.read_u8()? & interrupts::ALL;
        self.ie = r.read_u8()?;
        self.cycles = r.read_u64()?;
        Ok(())
    }
}

impl CpuBus for Bus {
    fn read(&mut self, addr: u16) -> u8 {
        self.step_components();
        if self.dma.is_active() && (0xFE00..=0xFE9F).contains(&addr) {
            return 0xFF;
        }
        self.raw_read(addr)
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.step_components();
        self.raw_write(addr, value);
    }

    fn tick(&mut self) {
        self.step_components();
    }

    fn pending_interrupts(&self) -> u8 {
        self.ie & self.if_ & interrupts::ALL
    }

    fn acknowledge_interrupt(&mut self, bit: u8) {
        self.if_ &= !bit;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bus() -> Bus {
        Bus::new(Cartridge::new(&vec![0u8; 0x8000]).expect("rom"), 48_000)
    }

    #[test]
    fn echo_ram_mirrors_wram() {
        let mut b = bus();
        b.write(0xC123, 0x5A);
        assert_eq!(b.read(0xE123), 0x5A);
        b.write(0xFDFF, 0x11);
        assert_eq!(b.read(0xDDFF), 0x11);
    }

    #[test]
    fn unusable_and_unmapped() {
        let mut b = bus();
        b.write(0xFEA0, 0x12);
        assert_eq!(b.read(0xFEA0), 0x00);
        assert_eq!(b.read(0xFF03), 0xFF);
        b.write(0xFF03, 0x12);
        assert_eq!(b.read(0xFF03), 0xFF);
        b.write(0xFF50, 1);
        assert_eq!(b.read(0xFF50), 0xFF);
    }

    #[test]
    fn if_ie_hram() {
        let mut b = bus();
        assert_eq!(b.read(0xFF0F) & 0xE0, 0xE0);
        b.write(0xFF0F, 0xFF);
        assert_eq!(b.read(0xFF0F), 0xFF);
        b.write(0xFFFF, 0xA5);
        assert_eq!(b.read(0xFFFF), 0xA5);
        b.write(0xFF80, 7);
        b.write(0xFFFE, 9);
        assert_eq!((b.read(0xFF80), b.read(0xFFFE)), (7, 9));
    }

    #[test]
    fn oam_dma_blocks_oam_reads() {
        let mut b = bus();
        // Turn the LCD off so the PPU never blocks OAM (modes 2/3) and the
        // test isolates the OAM DMA behaviour.
        b.write(0xFF40, 0x00);
        b.write(0xC000, 0x77);
        b.write(0xFF46, 0xC0);
        assert_eq!(b.read(0xFE00), 0xFF);
        for _ in 0..170 {
            b.tick();
        }
        assert_eq!(b.read(0xFE00), 0x77);
    }

    #[test]
    fn save_load_round_trip() {
        let mut a = bus();
        a.write(0xC000, 0x42);
        a.write(0xFF80, 0x24);
        a.write(0xFFFF, 0x1F);
        a.write(0xFF07, 5);
        for _ in 0..100 {
            a.tick();
        }
        let mut w = StateWriter::new();
        a.save_state(&mut w);
        let bytes = w.into_bytes();
        let mut b = bus();
        let mut r = StateReader::new(&bytes);
        b.load_state(&mut r).expect("load");
        assert!(r.is_finished());
        assert_eq!(b.peek(0xC000), 0x42);
        assert_eq!(b.peek(0xFF80), 0x24);
        assert_eq!(b.peek(0xFFFF), 0x1F);
        assert_eq!(b.peek(0xFF05), a.peek(0xFF05));
        assert_eq!(b.cycles(), a.cycles());
    }
}
