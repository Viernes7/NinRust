//! Sega 315-5313 VDP: ports, memories, DMA and timing (F8.3).
//!
//! Pixel drawing lives in [`render`]; this module owns the registers,
//! memories, control/data ports, DMA engines, per-line timing and the
//! interrupt flags. The bus drives it through the public methods of [`Vdp`].

mod color;
mod dma;
mod hvlatch;
mod memory;
mod ports;
mod regs;
mod state;
mod timing;

pub mod render;

#[cfg(test)]
mod tests_dma;
#[cfg(test)]
mod tests_ports;
#[cfg(test)]
mod tests_timing;

pub use color::{LEVELS_HIGHLIGHT, LEVELS_NORMAL, LEVELS_SHADOW, Shade, cram_to_rgb};
pub use dma::DmaRequest;
pub use memory::VdpMemory;
pub use regs::{HScrollMode, VdpRegs};
pub use timing::LineEvents;

use ninrust_core::FrameBuffer;

/// Output frame width in pixels.
pub const FRAME_WIDTH: u32 = 320;
/// Output frame height in pixels.
pub const FRAME_HEIGHT: u32 = 224;

/// The Mega Drive video display processor.
#[derive(Debug, Clone)]
pub struct Vdp {
    regs: VdpRegs,
    mem: VdpMemory,
    pal: bool,
    /// Access code CD5..CD0.
    code: u8,
    /// Data port address.
    addr: u16,
    /// True after the first word of a two-word control command.
    pending: bool,
    /// A fill command waits for its data word.
    fill_pending: bool,
    /// DMA 68000 to VDP request not yet taken by the bus.
    dma_request: Option<DmaRequest>,
    /// Bytes left in the current DMA (drives the status DMA bit).
    dma_remaining: u32,
    /// DMA kind of `dma_remaining`: 0 = 68000 copy, 1 = fill, 2 = VRAM copy.
    dma_kind: u8,
    /// Current line number within the frame.
    line: u16,
    /// H-int line counter.
    hint_counter: u8,
    vint_flag: bool,
    vint_irq: bool,
    hint_irq: bool,
    sprite_overflow: bool,
    sprite_collision: bool,
    odd_frame: bool,
    /// HV counter value held by a light gun hit (register 0 bit 1).
    hv_latched: Option<u16>,
    /// Gun HV value held for the rest of the aimed line while the latch is
    /// disabled. Not serialised: it is cleared at every line start and a frame
    /// ends on a non-active line, so it is always `None` between frames.
    gun_hv: Option<u16>,
    /// External (level 2) interrupt pending.
    ext_irq: bool,
    frame: FrameBuffer,
}

impl Vdp {
    /// Creates a VDP in its power-on state.
    pub fn new(pal: bool) -> Self {
        let lines = if pal { 313 } else { 262 };
        Self {
            regs: VdpRegs::default(),
            mem: VdpMemory::default(),
            pal,
            code: 0,
            addr: 0,
            pending: false,
            fill_pending: false,
            dma_request: None,
            dma_remaining: 0,
            dma_kind: 0,
            line: lines - 1,
            hint_counter: 0,
            vint_flag: false,
            vint_irq: false,
            hint_irq: false,
            sprite_overflow: false,
            sprite_collision: false,
            odd_frame: false,
            hv_latched: None,
            gun_hv: None,
            ext_irq: false,
            frame: FrameBuffer::new(FRAME_WIDTH, FRAME_HEIGHT),
        }
    }

    /// The finished (or in-progress) output frame, 320 x 224 RGBA.
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    /// Register file, for the renderer.
    pub fn regs(&self) -> &VdpRegs {
        &self.regs
    }

    /// Memories, for the renderer.
    pub fn memory(&self) -> &VdpMemory {
        &self.mem
    }

    /// Mutable memories (debug and test access).
    pub fn memory_mut(&mut self) -> &mut VdpMemory {
        &mut self.mem
    }

    /// True for the PAL variant.
    pub fn is_pal(&self) -> bool {
        self.pal
    }

    /// Line number being displayed (0 at the first active line).
    pub fn current_line(&self) -> u16 {
        self.line
    }

    /// Number of lines in a frame (262 NTSC, 313 PAL).
    pub fn lines_per_frame(&self) -> u16 {
        if self.pal { 313 } else { 262 }
    }

    /// Number of active lines (224, or 240 on PAL with the V30 bit set).
    pub fn active_lines(&self) -> u16 {
        if self.pal && self.regs.v30_requested() {
            240
        } else {
            224
        }
    }

    /// Highest pending interrupt level for the 68000 (6, 4 or 0).
    pub fn interrupt_level(&self) -> u8 {
        if self.vint_irq {
            6
        } else if self.hint_irq {
            4
        } else if self.ext_irq {
            2
        } else {
            0
        }
    }

    /// Acknowledges an interrupt level, clearing its pending flag.
    pub fn int_ack(&mut self, level: u8) {
        match level {
            6 => self.vint_irq = false,
            4 => self.hint_irq = false,
            2 => self.ext_irq = false,
            _ => {}
        }
    }

    /// Bytes the DMA may move on the current line for the given kind.
    pub(crate) fn blanking(&self) -> bool {
        self.line >= self.active_lines() || !self.regs.display_enabled()
    }
}
