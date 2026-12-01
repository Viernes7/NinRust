//! 68000 and Z80 memory maps: owner of every device on the board.

mod gun;
mod map68k;
mod state;
#[cfg(test)]
mod tests_bus;
mod z80view;

pub use gun::{GUN_H32_X_OFFSET_MCLK, GUN_LATCH_DELAY_MCLK, gun_h32_x_offset_mclk};
pub use z80view::Z80View;

use crate::audio::AudioMixer;
use crate::cart::Cartridge;
use crate::io::Io;
use crate::psg::Psg;
use crate::vdp::{LineEvents, Vdp};
use crate::ym2612::Ym2612;
use ninrust_core::PointerState;

/// Work RAM size (64 KiB).
pub const WORK_RAM_SIZE: usize = 0x1_0000;
/// Z80 RAM size (8 KiB).
pub const Z80_RAM_SIZE: usize = 0x2000;

/// The system bus: cartridge, RAMs, VDP, sound chips, I/O and mixer.
pub struct Bus {
    /// Cartridge.
    pub cart: Cartridge,
    /// 64 KiB work RAM.
    pub work_ram: Box<[u8; WORK_RAM_SIZE]>,
    /// 8 KiB Z80 RAM.
    pub z80_ram: Box<[u8; Z80_RAM_SIZE]>,
    /// Video chip.
    pub vdp: Vdp,
    /// FM chip.
    pub ym2612: Ym2612,
    /// Sound generator.
    pub psg: Psg,
    /// Controller ports and version register.
    pub io: Io,
    /// Audio mixer.
    pub mixer: AudioMixer,
    pub(crate) bank: u32,
    pub(crate) busreq: bool,
    pub(crate) reset_held: bool,
    pub(crate) reset_pending: bool,
    pub(crate) z80_int: bool,
    pub(crate) mclk_in_line: u32,
    pub(crate) stall: u32,
    pub(crate) pointer: PointerState,
    /// H32 light gun aim offset in MCLK, chosen from the cartridge header.
    pub(crate) gun_h32_x_offset: u32,
}

impl Bus {
    /// Builds the bus around a cartridge. The Z80 starts in reset.
    pub fn new(cart: Cartridge, pal: bool) -> Self {
        let regions = cart.region_codes();
        let overseas = pal || regions.usa || regions.europe || !regions.japan;
        let six = cart.header().supports_six_button();
        let mclk = if pal { 53_203_424 } else { 53_693_175 };
        Self {
            cart,
            work_ram: Box::new([0; WORK_RAM_SIZE]),
            z80_ram: Box::new([0; Z80_RAM_SIZE]),
            vdp: Vdp::new(pal),
            ym2612: Ym2612::new(),
            psg: Psg::new(),
            io: Io::new(pal, overseas, six),
            mixer: AudioMixer::new(mclk, 48_000),
            bank: 0,
            busreq: false,
            reset_held: true,
            reset_pending: false,
            z80_int: false,
            mclk_in_line: 0,
            stall: 0,
            pointer: PointerState::default(),
            gun_h32_x_offset: 0,
        }
    }

    /// Creates the Z80 view of the bus.
    pub fn z80_view(&mut self) -> Z80View<'_> {
        Z80View(self)
    }

    /// True when the 68000 has requested (and holds) the Z80 bus.
    pub fn z80_busreq(&self) -> bool {
        self.busreq
    }

    /// True while the Z80 reset line is held low.
    pub fn z80_reset_held(&self) -> bool {
        self.reset_held
    }

    /// True when the Z80 should execute (no bus request, not in reset).
    pub fn z80_running(&self) -> bool {
        !self.busreq && !self.reset_held
    }

    /// Returns true once after the reset line was asserted (reset the Z80 CPU).
    pub fn take_z80_reset_request(&mut self) -> bool {
        std::mem::take(&mut self.reset_pending)
    }

    /// Drives the Z80 INT line (set at the start of V-blank, cleared later).
    pub fn set_z80_int(&mut self, asserted: bool) {
        self.z80_int = asserted;
    }

    /// 68000 halt cycles accumulated by DMA since the last call.
    pub fn take_stall_cycles(&mut self) -> u32 {
        std::mem::take(&mut self.stall)
    }

    /// MCLK position inside the current scanline.
    pub fn mclk_in_line(&self) -> u32 {
        self.mclk_in_line
    }

    /// Starts a scanline: resets the line position and steps the VDP.
    pub fn begin_line(&mut self) -> LineEvents {
        self.mclk_in_line = 0;
        self.vdp.start_line()
    }

    /// Accounts for executed 68000 cycles (line position, YM2612, pads).
    pub fn advance(&mut self, m68k_cycles: u32) {
        self.mclk_in_line = self
            .mclk_in_line
            .saturating_add(m68k_cycles.saturating_mul(7));
        self.ym2612.clock(m68k_cycles);
        self.io.tick(m68k_cycles);
    }
}
