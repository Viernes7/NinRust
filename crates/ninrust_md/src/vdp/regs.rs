//! VDP register file and typed accessors used by the renderer.

/// The 24 VDP registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VdpRegs(pub [u8; 24]);

/// Horizontal scroll mode (register 11 bits 1-0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HScrollMode {
    /// One scroll value for the whole screen.
    Screen,
    /// One value per 8-line cell row.
    Cell,
    /// One value per line.
    Line,
}

impl VdpRegs {
    fn bit(&self, reg: usize, bit: u8) -> bool {
        self.0[reg] >> bit & 1 == 1
    }

    /// Register 0 bit 4: horizontal interrupt enable.
    pub fn hint_enabled(&self) -> bool {
        self.bit(0, 4)
    }

    /// Register 0 bit 5: blank the leftmost 8 pixels.
    pub fn left_column_blank(&self) -> bool {
        self.bit(0, 5)
    }

    /// Register 0 bit 1: HV counter latch enable (M3).
    pub fn hv_latch_enabled(&self) -> bool {
        self.bit(0, 1)
    }

    /// Register 1 bit 6: display enable.
    pub fn display_enabled(&self) -> bool {
        self.bit(1, 6)
    }

    /// Register 1 bit 5: vertical interrupt enable.
    pub fn vint_enabled(&self) -> bool {
        self.bit(1, 5)
    }

    /// Register 1 bit 4: DMA enable.
    pub fn dma_enabled(&self) -> bool {
        self.bit(1, 4)
    }

    /// Register 1 bit 3: 30-row (240 line) mode request (honoured only on PAL).
    pub fn v30_requested(&self) -> bool {
        self.bit(1, 3)
    }

    /// Register 11 bit 3: external (level 2) interrupt enable.
    pub fn ext_int_enabled(&self) -> bool {
        self.bit(11, 3)
    }

    /// Plane A name table address in VRAM.
    pub fn plane_a_addr(&self) -> u16 {
        u16::from(self.0[2] & 0x38) << 10
    }

    /// Window name table address in VRAM (H40 ignores the lowest bit).
    pub fn window_addr(&self) -> u16 {
        let mask = if self.h40() { 0x3C } else { 0x3E };
        u16::from(self.0[3] & mask) << 10
    }

    /// Plane B name table address in VRAM.
    pub fn plane_b_addr(&self) -> u16 {
        u16::from(self.0[4] & 0x07) << 13
    }

    /// Sprite attribute table address in VRAM (H40 ignores the lowest bit).
    pub fn sprite_table_addr(&self) -> u16 {
        let mask = if self.h40() { 0x7E } else { 0x7F };
        u16::from(self.0[5] & mask) << 9
    }

    /// Background colour as a CRAM index (palette * 16 + entry).
    pub fn background_index(&self) -> usize {
        usize::from(self.0[7] & 0x3F)
    }

    /// H-int line interval (register 10).
    pub fn hint_interval(&self) -> u8 {
        self.0[10]
    }

    /// Register 11 bit 2: per-2-cell-column vertical scroll.
    pub fn vscroll_per_column(&self) -> bool {
        self.bit(11, 2)
    }

    /// Horizontal scroll mode (the prohibited value 1 acts as cell mode).
    pub fn hscroll_mode(&self) -> HScrollMode {
        match self.0[11] & 3 {
            0 => HScrollMode::Screen,
            3 => HScrollMode::Line,
            _ => HScrollMode::Cell,
        }
    }

    /// True in 40-cell (320 pixel) mode (register 12 bits 7 and 0).
    pub fn h40(&self) -> bool {
        self.0[12] & 0x81 != 0
    }

    /// Visible width in pixels (320 or 256).
    pub fn screen_width(&self) -> u32 {
        if self.h40() { 320 } else { 256 }
    }

    /// Register 12 bit 3: shadow/highlight mode.
    pub fn shadow_highlight(&self) -> bool {
        self.bit(12, 3)
    }

    /// Interlace mode: 0 off, 1 normal interlace, 3 double resolution.
    pub fn interlace_mode(&self) -> u8 {
        (self.0[12] >> 1) & 3
    }

    /// Horizontal scroll table address in VRAM.
    pub fn hscroll_table_addr(&self) -> u16 {
        u16::from(self.0[13] & 0x3F) << 10
    }

    /// Auto-increment applied after each data port access.
    pub fn auto_increment(&self) -> u8 {
        self.0[15]
    }

    /// Plane width in cells (32, 64 or 128; the prohibited value gives 32).
    pub fn plane_width_cells(&self) -> u32 {
        Self::size_cells(self.0[16] & 3)
    }

    /// Plane height in cells (32, 64 or 128; the prohibited value gives 32).
    pub fn plane_height_cells(&self) -> u32 {
        Self::size_cells((self.0[16] >> 4) & 3)
    }

    fn size_cells(code: u8) -> u32 {
        match code {
            1 => 64,
            3 => 128,
            _ => 32,
        }
    }

    /// Window horizontal split in cells and whether the window is on the right.
    ///
    /// Register 17 (WHP) is expressed in units of 2 cells (16 pixels).
    pub fn window_h(&self) -> (u32, bool) {
        (u32::from(self.0[17] & 0x1F) * 2, self.bit(17, 7))
    }

    /// Window vertical split in cells and whether the window is at the bottom.
    ///
    /// Unlike register 17, register 18 (WVP) is expressed in units of a single
    /// cell (8 lines), so its 5-bit value is the cell count with no scaling.
    pub fn window_v(&self) -> (u32, bool) {
        (u32::from(self.0[18] & 0x1F), self.bit(18, 7))
    }

    /// DMA length in words (0 means 0x10000).
    pub fn dma_length(&self) -> u32 {
        match u32::from(self.0[19]) | u32::from(self.0[20]) << 8 {
            0 => 0x10000,
            n => n,
        }
    }

    /// DMA source as a 68000 byte address (68000 to VDP mode).
    pub fn dma_source_68k(&self) -> u32 {
        (u32::from(self.0[23] & 0x7F) << 17)
            | (u32::from(self.0[22]) << 9)
            | (u32::from(self.0[21]) << 1)
    }

    /// DMA mode bits (register 23 bits 7-6): 0/1 = 68000, 2 = fill, 3 = copy.
    pub fn dma_mode(&self) -> u8 {
        self.0[23] >> 6
    }
}
