//! Game Boy Advance PPU: memories, registers, timing and background modes 0-5.
//!
//! Lines are rendered when HBlank starts; sprites, windows, blending and
//! mosaic plug into [`Ppu::compose`] in a later batch.

mod bg_affine;
mod bg_bitmap;
mod bg_text;
mod blend;
mod color;
mod line;
mod memory;
mod mosaic;
mod obj;
mod obj_pixel;
mod registers;
mod state;
mod timing;
mod window;

#[cfg(test)]
mod tests_bg;
#[cfg(test)]
mod tests_fx;
#[cfg(test)]
mod tests_mem;
#[cfg(test)]
mod tests_obj;
#[cfg(test)]
mod tests_timing;

use ninrust_core::video::FrameBuffer;

pub use color::bgr555_to_rgba;
pub use line::{HEIGHT, LayerLine, OPAQUE, WIDTH};
pub use memory::{OAM_SIZE, PAL_SIZE, VRAM_SIZE};
pub use timing::{FRAME_CYCLES, HBLANK_START, LINE_CYCLES, PpuEvents, TOTAL_LINES, VISIBLE_LINES};

/// The GBA picture processing unit.
pub struct Ppu {
    pub(crate) vram: Vec<u8>,
    pub(crate) pal: Vec<u8>,
    pub(crate) oam: Vec<u8>,
    pub(crate) regs: [u16; registers::REG_COUNT],
    pub(crate) ref_x: [i32; 2],
    pub(crate) ref_y: [i32; 2],
    pub(crate) cycle: u32,
    pub(crate) line: u32,
    pub(crate) frame_count: u64,
    pub(crate) frame: FrameBuffer,
    pub(crate) layers: [LayerLine; 4],
    pub(crate) obj: obj::ObjLine,
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    /// Power-on state.
    pub fn new() -> Self {
        let mut regs = [0u16; registers::REG_COUNT];
        for base in [16, 24] {
            regs[base] = 0x100;
            regs[base + 3] = 0x100;
        }
        Self {
            vram: vec![0; VRAM_SIZE],
            pal: vec![0; PAL_SIZE],
            oam: vec![0; OAM_SIZE],
            regs,
            ref_x: [0; 2],
            ref_y: [0; 2],
            cycle: 0,
            line: 0,
            frame_count: 0,
            frame: FrameBuffer::new(WIDTH as u32, HEIGHT as u32),
            layers: Default::default(),
            obj: Default::default(),
        }
    }

    /// The 240x160 RGBA picture.
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }
}
