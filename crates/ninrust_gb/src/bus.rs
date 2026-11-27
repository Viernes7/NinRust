//! System bus: memory map, I/O registers and per-M-cycle component stepping.

use ninrust_core::{CoreResult, InputState, StateReader, StateWriter};

use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::cpu::CpuBus;
use crate::dma::OamDma;
use crate::hdma::Hdma;
use crate::interrupts;
use crate::joypad::Joypad;
use crate::model::Model;
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::state::read_blob_exact;
use crate::timer::Timer;
use crate::wram::Wram;

const HRAM_SIZE: usize = 0x7F;

/// The Game Boy system bus; owns every component except the CPU.
#[derive(Debug, Clone)]
pub struct Bus {
    cartridge: Cartridge,
    wram: Wram,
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
    model: Model,
    key1_armed: bool,
    double_speed: bool,
    /// Alternates in double speed: the video side runs every second CPU cycle.
    phase: bool,
    video_cycles: u64,
    hdma: Hdma,
    hdma_pending: bool,
}

impl Bus {
    /// Creates a bus in the post-boot DMG state, producing audio at `sample_rate`.
    pub fn new(cartridge: Cartridge, sample_rate: u32) -> Self {
        Self::with_model(cartridge, sample_rate, Model::Dmg)
    }

    /// Creates a bus for `model`; `Model::Dmg` equals [`Bus::new`].
    pub fn with_model(cartridge: Cartridge, sample_rate: u32, model: Model) -> Self {
        Self {
            cartridge,
            wram: Wram::new(model.is_cgb()),
            hram: vec![0; HRAM_SIZE],
            ppu: Ppu::with_model(model),
            apu: Apu::new(sample_rate),
            timer: Timer::new(),
            serial: Serial::new(),
            joypad: Joypad::new(),
            dma: OamDma::new(),
            if_: 0x01,
            ie: 0x00,
            cycles: 0,
            model,
            key1_armed: false,
            double_speed: false,
            phase: false,
            video_cycles: 0,
            hdma: Hdma::new(),
            hdma_pending: false,
        }
    }

    /// Hardware model of this bus.
    pub fn model(&self) -> Model {
        self.model
    }

    /// Whether the CGB double-speed mode is active.
    pub fn double_speed(&self) -> bool {
        self.double_speed
    }

    /// Elapsed time in normal-speed M-cycles (PPU time): equals
    /// [`Bus::cycles`] at normal speed, half the CPU cycles in double speed.
    pub fn video_cycles(&self) -> u64 {
        self.video_cycles
    }

    fn cgb(&self) -> bool {
        self.model.is_cgb()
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
        self.cycles = self.cycles.wrapping_add(1);
        if self.double_speed {
            self.phase = !self.phase;
            if self.phase {
                return self.hblank_check();
            }
        }
        self.if_ |= self.ppu.tick() & interrupts::ALL;
        self.apu.tick();
        self.cartridge.tick_rtc();
        self.video_cycles = self.video_cycles.wrapping_add(1);
        self.hblank_check();
    }

    /// Records an H-blank entry for a running H-blank transfer.
    fn hblank_check(&mut self) {
        if self.cgb() && self.ppu.take_hblank_entry() && self.hdma.is_active() {
            self.hdma_pending = true;
        }
    }

    /// Copies one 16-byte block to VRAM and stalls the CPU for it.
    fn copy_block(&mut self) {
        let (src, dst) = (self.hdma.src(), self.hdma.dst());
        for i in 0..16u16 {
            let byte = self.raw_read(src.wrapping_add(i));
            self.ppu
                .write_vram(0x8000 | (dst.wrapping_add(i) & 0x1FFF), byte);
        }
        self.hdma.advance_block();
        let stall = if self.double_speed { 16 } else { 8 };
        for _ in 0..stall {
            self.step_components();
        }
    }

    /// Runs the H-blank block recorded by `step_components`, if any.
    fn run_pending_hdma(&mut self) {
        if self.hdma_pending {
            self.hdma_pending = false;
            if self.hdma.is_active() {
                self.copy_block();
            }
        }
    }

    fn write_hdma5(&mut self, value: u8) {
        if value & 0x80 == 0 {
            if self.hdma.is_active() {
                self.hdma.cancel();
                self.hdma_pending = false;
            } else {
                self.hdma.start_general(value);
                for _ in 0..=(value & 0x7F) {
                    self.copy_block();
                }
            }
        } else {
            self.hdma.start_hblank(value);
            // Simplification: with the LCD off no H-blank ever comes.
            if self.ppu.read_register(0xFF40) & 0x80 == 0 {
                self.copy_block();
            }
        }
    }

    /// Side-effect free read ignoring DMA blocking.
    fn raw_read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF => self.cartridge.read_rom(addr),
            0x8000..=0x9FFF => self.ppu.read_vram(addr),
            0xA000..=0xBFFF => self.cartridge.read_ram(addr),
            0xC000..=0xFDFF => self.wram.read(addr),
            0xFE00..=0xFE9F => self.ppu.read_oam(addr),
            0xFEA0..=0xFEFF => 0x00,
            0xFF00 => self.joypad.read(),
            0xFF01..=0xFF02 => self.serial.read(addr),
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF0F => 0xE0 | self.if_,
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF46 => self.dma.read(),
            0xFF40..=0xFF4B => self.ppu.read_register(addr),
            0xFF4F | 0xFF68..=0xFF6B if self.cgb() => self.ppu.read_register(addr),
            0xFF4D if self.cgb() => {
                0x7E | u8::from(self.double_speed) << 7 | u8::from(self.key1_armed)
            }
            0xFF55 if self.cgb() => self.hdma.read5(),
            0xFF70 => self.wram.read_svbk(),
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
            0xC000..=0xFDFF => self.wram.write(addr, value),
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
            0xFF4F | 0xFF68..=0xFF6B if self.cgb() => self.ppu.write_register(addr, value),
            0xFF4D if self.cgb() => self.key1_armed = value & 1 != 0,
            0xFF51..=0xFF54 if self.cgb() => self.hdma.write_reg(addr, value),
            0xFF55 if self.cgb() => self.write_hdma5(value),
            0xFF70 => self.wram.write_svbk(value),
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
        w.write_blob(self.wram.bytes());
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
        if self.cgb() {
            let (src, dst, active, len) = self.hdma.state();
            w.write_u8(self.wram.bank());
            w.write_bool(self.key1_armed);
            w.write_bool(self.double_speed);
            w.write_bool(self.phase);
            w.write_u64(self.video_cycles);
            w.write_u16(src);
            w.write_u16(dst);
            w.write_bool(active);
            w.write_u8(len);
            w.write_bool(self.hdma_pending);
        }
    }

    /// Restores the state written by [`Bus::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.cartridge.load_state(r)?;
        read_blob_exact(r, self.wram.bytes_mut())?;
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
        self.video_cycles = self.cycles;
        if self.cgb() {
            self.wram.set_bank(r.read_u8()?);
            self.key1_armed = r.read_bool()?;
            self.double_speed = r.read_bool()?;
            self.phase = r.read_bool()?;
            self.video_cycles = r.read_u64()?;
            let (src, dst) = (r.read_u16()?, r.read_u16()?);
            let (active, len) = (r.read_bool()?, r.read_u8()?);
            self.hdma.set_state(src, dst, active, len);
            self.hdma_pending = r.read_bool()?;
            self.timer.set_double_speed(self.double_speed);
        }
        Ok(())
    }
}

impl CpuBus for Bus {
    fn read(&mut self, addr: u16) -> u8 {
        self.step_components();
        self.run_pending_hdma();
        if self.dma.is_active() && (0xFE00..=0xFE9F).contains(&addr) {
            return 0xFF;
        }
        self.raw_read(addr)
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.step_components();
        self.run_pending_hdma();
        self.raw_write(addr, value);
    }

    fn tick(&mut self) {
        self.step_components();
        self.run_pending_hdma();
    }

    fn speed_switch(&mut self) -> bool {
        if !self.cgb() || !self.key1_armed {
            return false;
        }
        self.double_speed = !self.double_speed;
        self.key1_armed = false;
        self.timer.set_double_speed(self.double_speed);
        true
    }

    fn pending_interrupts(&self) -> u8 {
        self.ie & self.if_ & interrupts::ALL
    }

    fn acknowledge_interrupt(&mut self, bit: u8) {
        self.if_ &= !bit;
    }
}

#[cfg(test)]
#[path = "bus_tests.rs"]
mod tests;
