//! Pixel processing unit (DMG): line timing, STAT interrupts, CPU access
//! blocking and a scanline renderer executed when mode 3 starts.
//!
//! Mode 3 always lasts 172 dots (no SCX/window/sprite penalties) and each
//! line is rendered in one go, so mid-line register changes are not seen.

mod background;
mod cgb;
mod cgb_regs;
mod modes;
pub mod palette;
mod registers;
mod sprites;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cgb;

use ninrust_core::{CoreResult, FrameBuffer, StateReader, StateWriter};

use crate::interrupts;
use crate::model::Model;
use crate::state::read_blob_exact;
use modes::{DOTS_PER_LINE, LINES_PER_FRAME, MODE0_START, MODE3_START, Mode, VBLANK_LINE};
use palette::{DMG_SHADES, map_color, rgb555_to_rgba};
use registers::{LCDC_BG_ENABLE, LCDC_LCD_ENABLE, LCDC_OBJ_ENABLE, Registers};

/// Visible screen width in pixels.
pub const SCREEN_WIDTH: u32 = 160;
/// Visible screen height in pixels.
pub const SCREEN_HEIGHT: u32 = 144;

const WIDTH: usize = SCREEN_WIDTH as usize;
const PIXELS: usize = WIDTH * SCREEN_HEIGHT as usize;

/// Game Boy / Game Boy Color pixel processing unit.
#[derive(Debug, Clone)]
pub struct Ppu {
    vram: Vec<u8>,
    oam: Vec<u8>,
    regs: Registers,
    ly: u8,
    dot: u32,
    stat_line: bool,
    pending_irq: u8,
    window_line: u8,
    wy_latched: bool,
    model: Model,
    vram_bank: u8,
    bg_pal: Vec<u8>,
    obj_pal: Vec<u8>,
    bcps: u8,
    ocps: u8,
    hblank_entry: bool,
    /// DMG: shades (0-3) of the frame being drawn.
    back: Vec<u8>,
    /// CGB: RGB555 colours of the frame being drawn (empty in DMG).
    back_cgb: Vec<u16>,
    frame: FrameBuffer,
    frame_ready: bool,
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    /// Creates a PPU in the post-boot state (LCDC 0x91, BGP 0xFC).
    pub fn new() -> Self {
        Self::with_model(Model::Dmg)
    }

    /// Creates a PPU for `model`. CGB adds VRAM bank 1 (VBK, 0xFF4F), colour
    /// palettes (0xFF68-0xFF6B) and map attributes; DMG equals [`Ppu::new`].
    pub fn with_model(model: Model) -> Self {
        let cgb = model.is_cgb();
        Self {
            vram: vec![0; if cgb { 0x4000 } else { 0x2000 }],
            oam: vec![0; 0xA0],
            regs: Registers::new(),
            ly: 0,
            dot: 0,
            stat_line: false,
            pending_irq: 0,
            window_line: 0,
            wy_latched: false,
            model,
            vram_bank: 0,
            bg_pal: vec![0xFF; if cgb { 64 } else { 0 }],
            obj_pal: vec![0xFF; if cgb { 64 } else { 0 }],
            bcps: 0,
            ocps: 0,
            hblank_entry: false,
            back: vec![0; PIXELS],
            back_cgb: vec![0x7FFF; if cgb { PIXELS } else { 0 }],
            frame: FrameBuffer::new(SCREEN_WIDTH, SCREEN_HEIGHT),
            frame_ready: false,
        }
    }

    /// Returns `true` once each time mode 0 (H-blank) starts on a visible
    /// line (0-143) with the LCD on; drives CGB H-blank DMA.
    pub fn take_hblank_entry(&mut self) -> bool {
        std::mem::take(&mut self.hblank_entry)
    }

    /// Index into VRAM of CPU address `addr` for the selected bank.
    fn vram_index(&self, addr: u16) -> usize {
        usize::from(addr & 0x1FFF) + usize::from(self.vram_bank) * 0x2000
    }

    fn lcd_on(&self) -> bool {
        self.regs.has(LCDC_LCD_ENABLE)
    }

    fn mode(&self) -> Mode {
        if self.lcd_on() {
            Mode::at(self.ly, self.dot)
        } else {
            Mode::HBlank
        }
    }

    /// Reads VRAM (0x8000-0x9FFF); returns 0xFF while the PPU is drawing.
    pub fn read_vram(&self, addr: u16) -> u8 {
        if self.mode() == Mode::Drawing {
            return 0xFF;
        }
        self.vram
            .get(self.vram_index(addr))
            .copied()
            .unwrap_or(0xFF)
    }

    /// Writes VRAM (0x8000-0x9FFF); ignored while the PPU is drawing.
    pub fn write_vram(&mut self, addr: u16, value: u8) {
        if self.mode() == Mode::Drawing {
            return;
        }
        let index = self.vram_index(addr);
        if let Some(b) = self.vram.get_mut(index) {
            *b = value;
        }
    }

    fn oam_blocked(&self) -> bool {
        matches!(self.mode(), Mode::OamScan | Mode::Drawing)
    }

    /// Reads OAM (0xFE00-0xFE9F) from the CPU; 0xFF during modes 2 and 3.
    pub fn read_oam(&self, addr: u16) -> u8 {
        if self.oam_blocked() {
            return 0xFF;
        }
        self.oam
            .get(usize::from(addr.wrapping_sub(0xFE00)))
            .copied()
            .unwrap_or(0xFF)
    }

    /// Writes OAM (0xFE00-0xFE9F) from the CPU; ignored during modes 2 and 3.
    pub fn write_oam(&mut self, addr: u16, value: u8) {
        if !self.oam_blocked() {
            self.write_oam_dma(addr.wrapping_sub(0xFE00) as u8, value);
        }
    }

    /// Writes OAM byte `index` (0-159) from OAM DMA, bypassing mode blocking.
    pub fn write_oam_dma(&mut self, index: u8, value: u8) {
        if let Some(b) = self.oam.get_mut(usize::from(index)) {
            *b = value;
        }
    }

    /// Reads an LCD register (0xFF40-0xFF4B, except 0xFF46 which the bus owns).
    pub fn read_register(&self, addr: u16) -> u8 {
        match addr {
            0xFF41 => {
                let coincidence = if self.ly == self.regs.lyc { 0x04 } else { 0 };
                let mode = if self.lcd_on() { self.mode() as u8 } else { 0 };
                0x80 | self.regs.stat_enable | coincidence | mode
            }
            0xFF44 => self.ly,
            0xFF4F | 0xFF68..=0xFF6B => self.cgb_read_register(addr),
            _ => self.regs.read_plain(addr).unwrap_or(0xFF),
        }
    }

    /// Writes an LCD register (0xFF40-0xFF4B, except 0xFF46).
    pub fn write_register(&mut self, addr: u16, value: u8) {
        match addr {
            0xFF40 => self.write_lcdc(value),
            0xFF41 => {
                self.regs.stat_enable = value & 0x78;
                self.refresh_stat_line();
            }
            0xFF44 => {}
            0xFF4F | 0xFF68..=0xFF6B => self.cgb_write_register(addr, value),
            0xFF45 => {
                self.regs.lyc = value;
                self.refresh_stat_line();
            }
            _ => {
                self.regs.write_plain(addr, value);
            }
        }
    }

    fn write_lcdc(&mut self, value: u8) {
        let was_on = self.lcd_on();
        self.regs.lcdc = value;
        let now_on = self.lcd_on();
        if was_on && !now_on {
            self.ly = 0;
            self.dot = 0;
            self.stat_line = false;
            self.window_line = 0;
            self.wy_latched = false;
            self.back.fill(0);
            self.back_cgb.fill(0x7FFF);
            self.frame.fill(DMG_SHADES[0]);
            self.frame_ready = true;
        } else if !was_on && now_on {
            self.ly = 0;
            self.dot = 0;
            self.refresh_stat_line();
        }
    }

    /// Re-evaluates the STAT line and queues an interrupt on a rising edge.
    fn refresh_stat_line(&mut self) {
        self.pending_irq |= self.update_stat_line();
    }

    fn update_stat_line(&mut self) -> u8 {
        let level = self.lcd_on()
            && modes::stat_line(
                self.regs.stat_enable,
                self.mode(),
                self.ly,
                self.dot,
                self.ly == self.regs.lyc,
            );
        let rising = level && !self.stat_line;
        self.stat_line = level;
        if rising { interrupts::STAT } else { 0 }
    }

    /// Advances one M-cycle (4 dots); returns interrupt bits to request
    /// (`interrupts::VBLANK` and/or `interrupts::STAT`).
    pub fn tick(&mut self) -> u8 {
        let mut irq = std::mem::take(&mut self.pending_irq);
        if !self.lcd_on() {
            return irq;
        }
        let previous = self.dot;
        self.dot += 4;
        if self.dot >= DOTS_PER_LINE {
            self.dot -= DOTS_PER_LINE;
            self.ly += 1;
            if self.ly >= LINES_PER_FRAME {
                self.ly = 0;
                self.window_line = 0;
                self.wy_latched = false;
            }
            if self.ly == VBLANK_LINE {
                irq |= interrupts::VBLANK;
                self.present_frame();
            }
        } else if previous < MODE3_START && self.dot >= MODE3_START && self.ly < VBLANK_LINE {
            self.render_line();
        } else if previous < MODE0_START && self.dot >= MODE0_START && self.ly < VBLANK_LINE {
            self.hblank_entry = true;
        }
        irq | self.update_stat_line()
    }

    /// Converts the finished back buffer into the front RGBA frame.
    fn present_frame(&mut self) {
        let out = self.frame.pixels_mut().chunks_exact_mut(4);
        if self.model.is_cgb() {
            for (out, &rgb) in out.zip(&self.back_cgb) {
                out.copy_from_slice(&rgb555_to_rgba(rgb));
            }
        } else {
            for (out, &shade) in out.zip(&self.back) {
                out.copy_from_slice(&DMG_SHADES[usize::from(shade & 3)]);
            }
        }
        self.frame_ready = true;
    }

    fn render_line(&mut self) {
        if self.model.is_cgb() {
            self.render_line_cgb();
            return;
        }
        let ly = self.ly;
        if ly == self.regs.wy {
            self.wy_latched = true;
        }
        let mut bg = [0u8; WIDTH];
        let mut shades = [0u8; WIDTH];
        if self.regs.has(LCDC_BG_ENABLE) {
            let window = background::window_visible(&self.regs, self.wy_latched);
            let line = window.then_some(self.window_line);
            background::render_line(&self.vram, &self.regs, ly, line, &mut bg);
            if window {
                self.window_line = self.window_line.wrapping_add(1);
            }
            for (shade, &color) in shades.iter_mut().zip(&bg) {
                *shade = map_color(self.regs.bgp, color);
            }
        }
        if self.regs.has(LCDC_OBJ_ENABLE) {
            sprites::render_line(&self.oam, &self.vram, &self.regs, ly, &bg, &mut shades);
        }
        let start = usize::from(ly) * WIDTH;
        if let Some(dst) = self.back.get_mut(start..start + WIDTH) {
            dst.copy_from_slice(&shades);
        }
    }

    /// Last completed frame.
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    /// Returns `true` once each time a frame has been completed (V-blank entry).
    pub fn take_frame_ready(&mut self) -> bool {
        std::mem::take(&mut self.frame_ready)
    }

    /// Serializes the PPU state (the back buffer is not saved).
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_blob(&self.vram);
        w.write_blob(&self.oam);
        self.regs.save(w);
        w.write_u8(self.ly);
        w.write_u32(self.dot);
        w.write_bool(self.stat_line);
        w.write_u8(self.window_line);
        w.write_bool(self.wy_latched);
        if self.model.is_cgb() {
            w.write_u8(self.vram_bank);
            w.write_blob(&self.bg_pal);
            w.write_blob(&self.obj_pal);
            w.write_u8(self.bcps);
            w.write_u8(self.ocps);
        }
    }

    /// Restores the PPU state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        read_blob_exact(r, &mut self.vram)?;
        read_blob_exact(r, &mut self.oam)?;
        self.regs.load(r)?;
        self.ly = r.read_u8()?;
        self.dot = r.read_u32()?;
        self.stat_line = r.read_bool()?;
        self.window_line = r.read_u8()?;
        self.wy_latched = r.read_bool()?;
        if self.model.is_cgb() {
            self.vram_bank = r.read_u8()? & 1;
            read_blob_exact(r, &mut self.bg_pal)?;
            read_blob_exact(r, &mut self.obj_pal)?;
            self.bcps = r.read_u8()? & 0xBF;
            self.ocps = r.read_u8()? & 0xBF;
        }
        self.pending_irq = 0;
        Ok(())
    }
}
