//! The CPU bus: memory map, per-cycle ticking of PPU/APU/cartridge, DMA and
//! interrupt line tracking.

mod dma;
mod state;
#[cfg(test)]
mod tests;

use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::cpu::bus::{CpuBus, InterruptLines};
use crate::joypad::Joypads;
use crate::ppu::Ppu;
use crate::region::Region;
use ninrust_core::InputState;

/// PPU dots run before a read access within its CPU cycle (the rest run after).
///
/// The CPU samples the bus late in its cycle, and the blargg `ppu_vbl_nmi`
/// timings (NMI timing, even/odd frame skip) only line up when the access sees
/// the PPU two dots into the cycle; a split of 1 shifts every read by a dot.
const READ_PRE_DOTS: u32 = 2;
/// PPU dots run before a write access within its CPU cycle (the rest run after).
/// A $2001 write therefore lands two dots into the cycle, which together with
/// the one-dot rendering-enable latency in the PPU matches the odd-frame skip
/// window checked by `10-even_odd_timing`.
const WRITE_PRE_DOTS: u32 = 2;

/// The NES system bus.
///
/// PPU/CPU ratio: 3 dots per CPU cycle on NTSC; on PAL 3.2 (16 dots per 5
/// cycles), tracked by a fractional accumulator so cycles get 3 or 4 dots
/// (`3,3,3,3,4`). Within a cycle the first [`READ_PRE_DOTS`] / [`WRITE_PRE_DOTS`]
/// dots run before the access and the remainder after it.
pub struct Bus {
    region: Region,
    /// PAL only: dot remainder in fifths of a dot (0-4) carried between cycles.
    dot_rem: u8,
    ram: [u8; 0x800],
    ppu: Ppu,
    apu: Apu,
    cart: Cartridge,
    pads: Joypads,
    open_bus: u8,
    cycles: u64,
    nmi_latch: bool,
    nmi_prev: bool,
    prev: InterruptLines,
    cur: InterruptLines,
}

impl Bus {
    /// Builds an NTSC bus around `cart`; the APU outputs audio at `sample_rate`.
    pub fn new(cart: Cartridge, sample_rate: u32) -> Self {
        Self::with_region(cart, sample_rate, Region::Ntsc)
    }

    /// Builds a bus of the given region around `cart`.
    pub fn with_region(cart: Cartridge, sample_rate: u32, region: Region) -> Self {
        let mut pads = Joypads::new();
        pads.set_four_score(cart.four_score());
        Self {
            region,
            dot_rem: 0,
            ram: [0; 0x800],
            ppu: Ppu::with_region(region),
            apu: Apu::with_region(sample_rate, region),
            cart,
            pads,
            open_bus: 0,
            cycles: 0,
            nmi_latch: false,
            nmi_prev: false,
            prev: InterruptLines::default(),
            cur: InterruptLines::default(),
        }
    }

    /// The timing region of this bus.
    pub fn region(&self) -> Region {
        self.region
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

    /// The APU.
    pub fn apu(&self) -> &Apu {
        &self.apu
    }

    /// The cartridge.
    pub fn cart(&self) -> &Cartridge {
        &self.cart
    }

    /// The cartridge, mutably.
    pub fn cart_mut(&mut self) -> &mut Cartridge {
        &mut self.cart
    }

    /// Bus cycles elapsed.
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// Updates the controller state.
    pub fn set_input(&mut self, input: &InputState) {
        self.pads.set_input(input);
    }

    /// Reset button: clears interrupt tracking; RAM and cartridge are kept.
    pub fn soft_reset(&mut self) {
        self.ppu.reset();
        self.apu.reset();
        self.nmi_latch = false;
        self.nmi_prev = self.ppu.nmi_line();
        self.prev = InterruptLines::default();
        self.cur = InterruptLines::default();
    }

    /// Side-effect-free read for tests: RAM and PRG RAM only, 0 elsewhere.
    pub fn peek(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr & 0x7FF)],
            0x6000..=0x7FFF => self.cart.cpu_read(addr).unwrap_or(0),
            _ => 0,
        }
    }

    /// PPU dots belonging to the next CPU cycle: always 3 on NTSC; on PAL the
    /// accumulator yields 3,3,3,3,4 (16 dots every 5 cycles).
    fn cycle_dots(&mut self) -> u32 {
        if !self.region.is_pal() {
            return 3;
        }
        let acc = self.dot_rem + 16;
        self.dot_rem = acc % 5;
        u32::from(acc / 5)
    }

    /// Advances PPU, APU and cartridge by one CPU cycle and updates the
    /// interrupt lines.
    fn tick(&mut self) {
        let dots = self.cycle_dots();
        self.tick_ppu(dots);
        self.finish_cycle();
    }

    fn tick_ppu(&mut self, dots: u32) {
        for _ in 0..dots {
            self.ppu.tick(&mut self.cart);
        }
    }

    /// Second half of a cycle: APU, mapper and interrupt line tracking.
    fn finish_cycle(&mut self) {
        // The APU's IRQ output reaches the CPU one cycle after the flag becomes
        // readable: sample it before this cycle's APU tick.
        let apu_irq = self.apu.irq_line();
        self.apu.tick();
        self.cart.cpu_cycle();
        self.cycles += 1;
        let nmi = self.ppu.nmi_line();
        if nmi && !self.nmi_prev {
            self.nmi_latch = true;
        }
        self.nmi_prev = nmi;
        self.prev = self.cur;
        self.cur = InterruptLines {
            nmi: self.nmi_latch,
            irq: apu_irq || self.cart.irq_pending(),
        };
    }

    fn mem_read(&mut self, addr: u16) -> u8 {
        let value = match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr & 0x7FF)],
            0x2000..=0x3FFF => self.ppu.cpu_read(0x2000 | (addr & 7), &mut self.cart),
            0x4015 => return self.apu.read_status() | (self.open_bus & 0x20),
            0x4016 => self.pads.read(0) | (self.open_bus & 0xE0),
            0x4017 => self.pads.read(1) | (self.open_bus & 0xE0),
            0x4000..=0x401F => self.open_bus,
            _ => self.cart.cpu_read(addr).unwrap_or(self.open_bus),
        };
        self.open_bus = value;
        value
    }

    fn mem_write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram[usize::from(addr & 0x7FF)] = value,
            0x2000..=0x3FFF => {
                let reg = 0x2000 | (addr & 7);
                self.ppu.cpu_write(reg, value, &mut self.cart);
                self.cart.snoop_ppu_register(reg, value);
            }
            0x4014 => {}
            0x4016 => self.pads.write_strobe(value),
            0x4000..=0x4013 | 0x4015 | 0x4017 => self.apu.write(addr, value),
            0x4018..=0x401F => {}
            _ => self.cart.cpu_write(addr, value),
        }
    }

    /// One full cycle: access then tick.
    fn read_cycle(&mut self, addr: u16) -> u8 {
        let dots = self.cycle_dots();
        let pre = dots.min(READ_PRE_DOTS);
        self.tick_ppu(pre);
        let v = self.mem_read(addr);
        self.tick_ppu(dots - pre);
        self.finish_cycle();
        v
    }

    /// One full write cycle: PPU dots before the access, the rest after.
    fn write_cycle(&mut self, addr: u16, value: u8) {
        let dots = self.cycle_dots();
        let pre = dots.min(WRITE_PRE_DOTS);
        self.tick_ppu(pre);
        self.mem_write(addr, value);
        self.tick_ppu(dots - pre);
        self.finish_cycle();
    }
}

impl CpuBus for Bus {
    fn read(&mut self, addr: u16) -> u8 {
        self.service_dmc_dma();
        self.read_cycle(addr)
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.write_cycle(addr, value);
        if addr == 0x4014 {
            self.oam_dma(value);
        }
    }

    fn interrupts(&self) -> InterruptLines {
        self.prev
    }

    fn acknowledge_nmi(&mut self) {
        self.nmi_latch = false;
        self.prev.nmi = false;
        self.cur.nmi = false;
    }
}
