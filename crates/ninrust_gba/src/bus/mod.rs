//! The GBA memory bus: region decode, IO dispatch, wait states and device clocking.

mod cpu_bus;
mod dma_bus;
mod hle_bus;
mod io;
mod map;
mod state;
mod waits;

#[cfg(test)]
mod tests_bus;
#[cfg(test)]
mod tests_waits;

use crate::apu::Apu;
use crate::cart::Cartridge;
use crate::dma::Dma;
use crate::irq::{IRQ_HBLANK, IRQ_KEYPAD, IRQ_VBLANK, IRQ_VCOUNT, Irq};
use crate::keypad::Keypad;
use crate::ppu::Ppu;
use crate::timers::Timers;

/// EWRAM size in bytes.
pub const EWRAM_SIZE: usize = 0x4_0000;
/// IWRAM size in bytes.
pub const IWRAM_SIZE: usize = 0x8000;

/// BIOS read-protection value after the real BIOS finished its startup code.
pub const BIOS_LATCH_BOOT: u32 = 0xE129_F000;
/// BIOS read-protection value after returning from a SWI.
pub const BIOS_LATCH_SWI: u32 = 0xE3A0_2004;

/// Offset in the BIOS stub of the word fetched after the IRQ return instruction.
const IRQ_EXIT_PREFETCH: usize = 0x9C;

/// The system bus: owns every memory and device except the CPU.
pub struct Bus {
    bios: Box<[u8; 0x4000]>,
    ewram: Box<[u8]>,
    iwram: Box<[u8]>,
    pub(crate) ppu: Ppu,
    pub(crate) apu: Apu,
    pub(crate) cart: Cartridge,
    pub(crate) dma: Dma,
    pub(crate) timers: Timers,
    pub(crate) irq: Irq,
    pub(crate) keypad: Keypad,
    waitcnt: u16,
    postflg: u8,
    memctrl: u32,
    serial: [u16; 0x20],
    halted: bool,
    /// Address and value of the last opcode fetch (open bus).
    last_fetch_addr: u32,
    last_fetch: u32,
    /// Last opcode fetched from inside the BIOS (read-protection value).
    bios_latch: u32,
    key_irq_prev: bool,
    frame_done: bool,
    /// Cycles accumulated by accesses and not yet given to the devices.
    pending: u32,
    total_cycles: u64,
}

impl Bus {
    /// Creates a bus for `cart` with an APU producing `sample_rate` Hz audio.
    pub fn new(cart: Cartridge, sample_rate: u32) -> Self {
        let mut bios = crate::hle_bios::stub::bios_image();
        // Word fetched last when the IRQ handler returns: games probing the BIOS read
        // protection see the real BIOS epilogue opcode (`ldrb r12, [lr, #-2]`).
        bios[IRQ_EXIT_PREFETCH..IRQ_EXIT_PREFETCH + 4]
            .copy_from_slice(&0xE55E_C002u32.to_le_bytes());
        let mut apu = Apu::new(sample_rate);
        apu.write_io16(0x88, 0x200);
        Self {
            bios,
            ewram: vec![0; EWRAM_SIZE].into_boxed_slice(),
            iwram: vec![0; IWRAM_SIZE].into_boxed_slice(),
            ppu: Ppu::new(),
            apu,
            cart,
            dma: Dma::new(),
            timers: Timers::new(),
            irq: Irq::new(),
            keypad: Keypad::new(),
            waitcnt: 0,
            postflg: 1,
            memctrl: 0x0D00_0020,
            serial: [0; 0x20],
            halted: false,
            last_fetch_addr: 0,
            last_fetch: 0,
            bios_latch: BIOS_LATCH_BOOT,
            key_irq_prev: false,
            frame_done: false,
            pending: 0,
            total_cycles: 0,
        }
    }

    /// The video unit.
    pub fn ppu(&self) -> &Ppu {
        &self.ppu
    }

    /// The sound unit.
    pub fn apu(&self) -> &Apu {
        &self.apu
    }

    /// Mutable sound unit (audio draining).
    pub fn apu_mut(&mut self) -> &mut Apu {
        &mut self.apu
    }

    /// The cartridge.
    pub fn cart(&self) -> &Cartridge {
        &self.cart
    }

    /// Mutable cartridge (battery RAM).
    pub fn cart_mut(&mut self) -> &mut Cartridge {
        &mut self.cart
    }

    /// The DMA controller.
    pub fn dma(&self) -> &Dma {
        &self.dma
    }

    /// The interrupt controller.
    pub fn irq(&self) -> &Irq {
        &self.irq
    }

    /// Mutable interrupt controller.
    pub fn irq_mut(&mut self) -> &mut Irq {
        &mut self.irq
    }

    /// The timers.
    pub fn timers(&self) -> &Timers {
        &self.timers
    }

    /// Sets the pressed buttons (bit 0 = A ... bit 9 = L).
    pub fn set_keys(&mut self, mask: u16) {
        self.keypad.set_pressed(mask);
    }

    /// WAITCNT value.
    pub fn waitcnt(&self) -> u16 {
        self.waitcnt
    }

    /// POSTFLG value.
    pub fn postflg(&self) -> u8 {
        self.postflg
    }

    /// True while the CPU waits for an interrupt.
    pub fn halted(&self) -> bool {
        self.halted
    }

    /// Sets or clears the halt state.
    pub fn set_halted(&mut self, halted: bool) {
        self.halted = halted;
    }

    /// Total cycles given to the devices so far.
    pub fn total_cycles(&self) -> u64 {
        self.total_cycles
    }

    /// Returns (and clears) whether a frame finished since the last call.
    pub fn take_frame_done(&mut self) -> bool {
        std::mem::take(&mut self.frame_done)
    }

    /// Untimed byte read (HLE and tests).
    pub fn rd8_untimed(&mut self, addr: u32) -> u8 {
        self.rd8(addr)
    }

    /// Sets the value BIOS reads return while the CPU runs outside the BIOS.
    pub fn set_bios_latch(&mut self, value: u32) {
        self.bios_latch = value;
    }

    /// Untimed halfword read (HLE and tests).
    pub fn rd16_untimed(&mut self, addr: u32) -> u16 {
        self.rd16(addr)
    }

    /// Untimed word read (HLE and tests).
    pub fn rd32_untimed(&mut self, addr: u32) -> u32 {
        self.rd32(addr)
    }

    /// Untimed word write (HLE and tests).
    pub fn wr32_untimed(&mut self, addr: u32, v: u32) {
        self.wr32(addr, v);
    }

    /// Emulates the BIOS interrupt dispatcher bookkeeping: ORs the interrupts about to be
    /// serviced into the BIOS flag word at 0x03007FF8 (used by IntrWait/VBlankIntrWait).
    pub fn note_irq_entry(&mut self) {
        let bits = self.irq.ie() & self.irq.if_();
        let cur = self.rd16(0x0300_7FF8);
        self.wr16(0x0300_7FF8, cur | bits);
    }

    /// Cycles accumulated by accesses since the last [`Bus::sync`].
    pub fn pending_cycles(&self) -> u32 {
        self.pending
    }

    /// Gives the cycles accumulated by accesses to the devices.
    pub fn sync(&mut self) {
        let c = std::mem::take(&mut self.pending);
        self.tick(c);
    }

    /// Runs one pending DMA channel through the bus; returns the cycles it took.
    pub fn run_dma(&mut self) -> u32 {
        let mut dma = std::mem::take(&mut self.dma);
        let bits = dma.run(self);
        self.dma = dma;
        self.irq.request(bits);
        let c = std::mem::take(&mut self.pending);
        self.tick(c);
        c
    }

    /// Advances every device by `cycles`.
    pub fn tick(&mut self, cycles: u32) {
        if cycles == 0 {
            return;
        }
        self.total_cycles += u64::from(cycles);
        let ev = self.ppu.step(cycles);
        if ev.hblank_dma {
            self.dma.on_hblank();
        }
        if ev.vblank {
            self.dma.on_vblank();
        }
        if ev.irq_hblank {
            self.irq.request(IRQ_HBLANK);
        }
        if ev.irq_vblank {
            self.irq.request(IRQ_VBLANK);
        }
        if ev.irq_vcount {
            self.irq.request(IRQ_VCOUNT);
        }
        self.frame_done |= ev.frame_done;
        let tev = self.timers.step(cycles);
        for t in 0..2 {
            for _ in 0..tev.overflows[t] {
                let f = self.apu.timer_overflow(t);
                if f.a || f.b {
                    self.dma.on_fifo_request(f.a, f.b);
                }
            }
        }
        self.irq.request(tev.irq);
        self.apu.step(cycles);
        let cond = self.keypad.irq_condition();
        if cond && !self.key_irq_prev {
            self.irq.request(IRQ_KEYPAD);
        }
        self.key_irq_prev = cond;
    }
}
