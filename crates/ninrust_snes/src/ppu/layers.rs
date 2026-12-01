//! Per-line layer buffers: the contract between `render` (F9.8) and
//! `compose` (F9.9). Owned by the integrator; agents must not edit it.

/// One pixel of a background or sprite layer for the current line.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct LayerPixel {
    /// BGR555 colour, already resolved (CGRAM or direct colour).
    pub color: u16,
    /// `false` = transparent.
    pub opaque: bool,
    /// BG: 0/1 (tilemap bit); OBJ: 0..=3; mode 7 EXTBG BG2: pixel bit 7.
    pub priority: u8,
    /// OBJ only: palette 4..=7 (colour math allowed).
    pub math: bool,
}

/// Layers produced by `render_layers` for one line.
#[derive(Clone)]
pub struct LineLayers {
    /// BG1-BG4; `0..256` used, `0..512` in modes 5/6 (`hires`).
    pub bg: [[LayerPixel; 512]; 4],
    /// Sprites, 256 pixels.
    pub obj: [LayerPixel; 256],
    /// Modes 5/6: the BG arrays hold 512 pixels.
    pub hires: bool,
    /// More than 32 sprites on the line (STAT77 bit 6).
    pub range_over: bool,
    /// More than 34 sprite tiles on the line (STAT77 bit 7).
    pub time_over: bool,
    /// Backdrop colour (CGRAM 0, BGR555). Set by `Ppu::render_line` before
    /// `compose_line`; `render_layers` leaves it unchanged.
    pub backdrop: u16,
}

impl Default for LineLayers {
    fn default() -> Self {
        Self::new()
    }
}

impl LineLayers {
    /// Creates a fully transparent line.
    pub fn new() -> Self {
        Self {
            bg: [[LayerPixel::default(); 512]; 4],
            obj: [LayerPixel::default(); 256],
            hires: false,
            range_over: false,
            time_over: false,
            backdrop: 0,
        }
    }

    /// Makes every pixel transparent and clears the flags (keeps `backdrop`).
    pub fn clear(&mut self) {
        for layer in &mut self.bg {
            layer.fill(LayerPixel::default());
        }
        self.obj.fill(LayerPixel::default());
        self.hires = false;
        self.range_over = false;
        self.time_over = false;
    }
}
