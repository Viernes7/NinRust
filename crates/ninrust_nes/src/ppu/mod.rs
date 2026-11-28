//! PPU (Ricoh 2C02 NTSC / 2C07 PAL): 341 dots x 262 (NTSC) or 312 (PAL) scanlines, the real background and
//! sprite fetch pipeline (every access goes through [`bus::PpuBus`]), loopy
//! scrolling, sprite evaluation, VBlank/NMI timing and a 256x240 RGBA frame.
//!
//! One call to [`Ppu::tick`] advances exactly one dot. Within a dot the PPU
//! shifts the background registers, performs the fetch scheduled for that dot,
//! draws the pixel (dots 1-256) and finally advances the position.

pub mod bus;

mod background;
mod oam_bus;
mod palette;
mod registers;
mod render;
mod scroll;
mod sprites;
mod state;

#[cfg(test)]
mod test_bus;
#[cfg(test)]
mod tests_fetch;
#[cfg(test)]
mod tests_oam_bus;
#[cfg(test)]
mod tests_pal;
#[cfg(test)]
mod tests_registers;
#[cfg(test)]
mod tests_render;
#[cfg(test)]
mod tests_state;
#[cfg(test)]
mod tests_timing;

use crate::region::Region;
use bus::PpuBus;
use ninrust_core::video::FrameBuffer;

/// Width of the visible picture in pixels.
pub const SCREEN_WIDTH: u32 = 256;
/// Height of the visible picture in pixels.
pub const SCREEN_HEIGHT: u32 = 240;

/// Dots per scanline.
const DOTS_PER_LINE: u16 = crate::region::DOTS_PER_LINE as u16;

/// The NES picture processing unit.
#[derive(Debug, Clone)]
pub struct Ppu {
    region: Region,
    /// Scanline index of the pre-render line (261 NTSC, 311 PAL).
    pre_render_line: u16,
    ctrl: u8,
    mask: u8,
    vblank: bool,
    sprite0_hit: bool,
    overflow: bool,
    suppress_vblank: bool,
    /// Open-bus latch shared by all registers.
    latch: u8,
    read_buffer: u8,
    /// Current VRAM address (15 bits).
    v: u16,
    /// Temporary VRAM address (15 bits).
    t: u16,
    /// Fine X scroll (3 bits).
    x: u8,
    /// Write toggle shared by $2005 and $2006.
    w: bool,
    oam: [u8; 256],
    oam_addr: u8,
    sec_oam: [u8; 32],
    sec_count: u8,
    sec_zero: bool,
    palette: [u8; 32],
    nt_latch: u8,
    at_latch: u8,
    pat_lo_latch: u8,
    pat_hi_latch: u8,
    bg_lo: u16,
    bg_hi: u16,
    at_lo: u16,
    at_hi: u16,
    spr_count: u8,
    spr_zero: bool,
    spr_lo: [u8; 8],
    spr_hi: [u8; 8],
    spr_attr: [u8; 8],
    spr_x: [u8; 8],
    scanline: u16,
    dot: u16,
    odd_frame: bool,
    /// Rendering state sampled at dot 338 of the pre-render line: the odd-frame
    /// dot skip at 339 sees rendering enabled one dot late, like the hardware's
    /// enable latency.
    skip_armed: bool,
    frame_count: u64,
    frame_ready: bool,
    frame: FrameBuffer,
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    /// Creates an NTSC PPU in its power-on state: scanline 0, dot 0, even frame.
    pub fn new() -> Self {
        Self::with_region(Region::Ntsc)
    }

    /// Creates a PPU of the given region in its power-on state.
    pub fn with_region(region: Region) -> Self {
        Self {
            region,
            pre_render_line: region.pre_render_line(),
            ctrl: 0,
            mask: 0,
            vblank: false,
            sprite0_hit: false,
            overflow: false,
            suppress_vblank: false,
            latch: 0,
            read_buffer: 0,
            v: 0,
            t: 0,
            x: 0,
            w: false,
            oam: [0; 256],
            oam_addr: 0,
            sec_oam: [0xFF; 32],
            sec_count: 0,
            sec_zero: false,
            palette: [0; 32],
            nt_latch: 0,
            at_latch: 0,
            pat_lo_latch: 0,
            pat_hi_latch: 0,
            bg_lo: 0,
            bg_hi: 0,
            at_lo: 0,
            at_hi: 0,
            spr_count: 0,
            spr_zero: false,
            spr_lo: [0; 8],
            spr_hi: [0; 8],
            spr_attr: [0; 8],
            spr_x: [0; 8],
            scanline: 0,
            dot: 0,
            odd_frame: false,
            skip_armed: false,
            frame_count: 0,
            frame_ready: false,
            frame: FrameBuffer::new(SCREEN_WIDTH, SCREEN_HEIGHT),
        }
    }

    /// The timing region of this PPU.
    pub fn region(&self) -> Region {
        self.region
    }

    /// Reset button: clears PPUCTRL, PPUMASK, the write toggle and the read
    /// buffer. OAM, VRAM and palette RAM are kept.
    pub fn reset(&mut self) {
        self.ctrl = 0;
        self.mask = 0;
        self.w = false;
        self.read_buffer = 0;
    }

    /// Writes one byte of OAM DMA: `oam[oam_addr] = value`, then
    /// `oam_addr += 1` (same as a $2004 write outside rendering).
    pub fn write_oam_dma(&mut self, value: u8) {
        self.oam[usize::from(self.oam_addr)] = value;
        self.oam_addr = self.oam_addr.wrapping_add(1);
    }

    /// NMI output: VBlank flag AND PPUCTRL bit 7. The bus detects the rising
    /// edge.
    pub fn nmi_line(&self) -> bool {
        self.vblank && self.ctrl & 0x80 != 0
    }

    /// True once per frame (set at scanline 241 dot 1); cleared by this call.
    pub fn take_frame_ready(&mut self) -> bool {
        std::mem::take(&mut self.frame_ready)
    }

    /// The 256x240 RGBA frame being drawn.
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    /// Scanline of the next dot to be processed (0-261 NTSC, 0-311 PAL).
    pub fn scanline(&self) -> u16 {
        self.scanline
    }

    /// Dot of the next dot to be processed (0-340).
    pub fn dot(&self) -> u16 {
        self.dot
    }

    /// Number of completed frames.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// True when PPUMASK enables background or sprites.
    pub fn rendering_enabled(&self) -> bool {
        self.mask & 0x18 != 0
    }

    /// Advances the PPU by exactly one dot.
    pub fn tick<B: PpuBus>(&mut self, bus: &mut B) {
        let line = self.scanline;
        let dot = self.dot;
        let pre_render = self.pre_render_line;
        if line < 240 || line == pre_render {
            if self.rendering_enabled() {
                self.render_dot(bus);
            } else if line < 240 && (1..=256).contains(&dot) {
                self.draw_backdrop_pixel();
            }
        }
        if line == 241 && dot == 1 {
            if !self.suppress_vblank {
                self.vblank = true;
            }
            self.suppress_vblank = false;
            self.frame_ready = true;
        }
        if line == pre_render && dot == 1 {
            self.vblank = false;
            self.sprite0_hit = false;
            self.overflow = false;
        }
        if line == pre_render && dot == 338 {
            self.skip_armed = self.rendering_enabled();
        }
        // Only the NTSC 2C02 shortens odd frames; the PAL 2C07 has no dot skip.
        let skip_dot = line == pre_render
            && dot == 339
            && self.odd_frame
            && self.skip_armed
            && !self.region.is_pal();
        self.dot += 1;
        if skip_dot || self.dot >= DOTS_PER_LINE {
            self.dot = 0;
            self.scanline += 1;
            if self.scanline > pre_render {
                self.scanline = 0;
                self.odd_frame = !self.odd_frame;
                self.frame_count = self.frame_count.wrapping_add(1);
            }
        }
    }

    /// Work done on one dot of a rendering line (0-239 or the pre-render line) with rendering
    /// enabled.
    fn render_dot<B: PpuBus>(&mut self, bus: &mut B) {
        self.background_step(bus);
        if self.scanline < 240 && (1..=256).contains(&self.dot) {
            self.draw_pixel();
        }
        if self.dot >= 257 && self.dot <= 320 {
            self.sprite_step(bus);
        }
    }
}
