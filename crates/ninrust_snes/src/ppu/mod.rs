//! Picture processing unit: registers, VRAM/CGRAM/OAM and timing (F9.4).
//!
//! The `Ppu` owns the registers, the memories and the 256x224 frame buffer.
//! Register ports live in `ports`, state serialisation in `state`.

pub mod compose;
pub mod layers;
mod memory;
mod ports;
mod regs;
mod regs_query;
pub mod render;
mod state;
#[cfg(test)]
mod tests_ppu;

pub use memory::PpuMemory;
pub use regs::PpuRegs;

use ninrust_core::FrameBuffer;

use layers::LineLayers;

/// Visible frame width.
pub const FRAME_WIDTH: u32 = 256;
/// Visible frame height.
pub const FRAME_HEIGHT: u32 = 224;

/// The S-PPU.
pub struct Ppu {
    regs: PpuRegs,
    mem: PpuMemory,
    frame: FrameBuffer,
    layers: Box<LineLayers>,
    pal: bool,
    /// Latched horizontal counter (`OPHCT`).
    ophct: u16,
    /// Latched vertical counter (`OPVCT`).
    opvct: u16,
    /// Counters were latched since the last `STAT78` read.
    latched: bool,
    /// `OPHCT` read phase (false = low byte next).
    hct_high: bool,
    /// `OPVCT` read phase.
    vct_high: bool,
    /// Sprite range-over flag (`STAT77` bit 6).
    range_over: bool,
    /// Sprite time-over flag (`STAT77` bit 7).
    time_over: bool,
    /// Interlace field (`STAT78` bit 7).
    field: bool,
}

impl Ppu {
    /// Creates a PPU; `pal` selects the PAL `STAT78` flag.
    pub fn new(pal: bool) -> Self {
        let mut ppu = Self {
            regs: PpuRegs::default(),
            mem: PpuMemory::new(),
            frame: FrameBuffer::new(FRAME_WIDTH, FRAME_HEIGHT),
            layers: Box::new(LineLayers::new()),
            pal,
            ophct: 0,
            opvct: 0,
            latched: false,
            hct_high: false,
            vct_high: false,
            range_over: false,
            time_over: false,
            field: false,
        };
        ppu.regs.inidisp = 0x80;
        ppu
    }

    /// Resets registers and latches (memory contents are kept).
    pub fn reset(&mut self) {
        self.regs = PpuRegs {
            inidisp: 0x80,
            ..PpuRegs::default()
        };
        self.mem.reset_ports();
        self.ophct = 0;
        self.opvct = 0;
        self.latched = false;
        self.hct_high = false;
        self.vct_high = false;
        self.range_over = false;
        self.time_over = false;
        self.field = false;
    }

    /// Registers.
    pub fn regs(&self) -> &PpuRegs {
        &self.regs
    }

    /// Video memories.
    pub fn mem(&self) -> &PpuMemory {
        &self.mem
    }

    /// The finished (or in-progress) 256x224 frame.
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    /// Latches the H/V counters (`SLHV` read or `$4201` bit 7 falling edge).
    pub fn latch_hv(&mut self, h: u16, v: u16) {
        self.ophct = h & 0x1FF;
        self.opvct = v & 0x1FF;
        self.latched = true;
    }

    /// Line 0: clears the sprite flags and advances the interlace field.
    pub fn start_frame(&mut self) {
        self.range_over = false;
        self.time_over = false;
        self.field = self.regs.interlace() && !self.field;
    }

    /// Start of V-blank: reloads the OAM address from `OAMADD`.
    pub fn start_vblank(&mut self) {
        self.mem.reload_oam_addr();
    }

    /// First V-blank line: 225, or 240 with overscan.
    pub fn vblank_line(&self) -> u16 {
        if self.regs.overscan() { 240 } else { 225 }
    }

    /// Draws `line` (1..=224) into row `line - 1` of the frame buffer.
    pub fn render_line(&mut self, line: u16) {
        if !(1..=FRAME_HEIGHT as u16).contains(&line) {
            return;
        }
        let mut row = [[0, 0, 0, 255]; 256];
        if !self.regs.forced_blank() {
            self.layers.clear();
            render::render_layers(&self.regs, &self.mem, line, &mut self.layers);
            self.range_over |= self.layers.range_over;
            self.time_over |= self.layers.time_over;
            self.layers.backdrop = self.mem.cgram[0];
            compose::compose_line(&self.regs, &self.layers, &mut row);
        }
        let start = usize::from(line - 1) * FRAME_WIDTH as usize * 4;
        let dst = self.frame.pixels_mut();
        for (x, px) in row.iter().enumerate() {
            let o = start + x * 4;
            if let Some(slot) = dst.get_mut(o..o + 4) {
                slot.copy_from_slice(px);
            }
        }
    }
}
