//! Derived views of the PPU registers used by the renderer and compositor.

use super::PpuRegs;

impl PpuRegs {
    /// True while the screen is force-blanked (`INIDISP` bit 7).
    pub fn forced_blank(&self) -> bool {
        self.inidisp & 0x80 != 0
    }

    /// Master brightness 0..=15.
    pub fn brightness(&self) -> u8 {
        self.inidisp & 0x0F
    }

    /// Background mode 0..=7.
    pub fn mode(&self) -> u8 {
        self.bgmode & 7
    }

    /// Mode 1 BG3 priority bit.
    pub fn bg3_priority(&self) -> bool {
        self.bgmode & 8 != 0
    }

    /// True when `bg` (0..=3) uses 16x16 tiles (8x8 otherwise).
    pub fn bg_tile16(&self, bg: usize) -> bool {
        self.bgmode & (0x10 << (bg & 3)) != 0
    }

    /// Horizontal scroll of `bg` (0..=3), 10 bits.
    pub fn hofs(&self, bg: usize) -> u16 {
        self.bg_hofs[bg & 3] & 0x3FF
    }

    /// Tilemap base of `bg` as a VRAM word address.
    pub fn bg_map_base(&self, bg: usize) -> u16 {
        u16::from(self.bgsc[bg & 3] & 0xFC) << 8
    }

    /// Tilemap size bits of `bg`: bit 0 = wide, bit 1 = tall.
    pub fn bg_map_size(&self, bg: usize) -> u8 {
        self.bgsc[bg & 3] & 3
    }

    /// Character (tile data) base of `bg` as a VRAM word address.
    pub fn bg_char_base(&self, bg: usize) -> u16 {
        let byte = self.bgnba[(bg & 3) >> 1];
        let nibble = if bg & 1 == 0 { byte & 0x0F } else { byte >> 4 };
        u16::from(nibble) << 12
    }

    /// True when mosaic applies to `bg`.
    pub fn bg_mosaic(&self, bg: usize) -> bool {
        self.mosaic & (1 << (bg & 3)) != 0
    }

    /// Mosaic block size in pixels (1..=16).
    pub fn mosaic_size(&self) -> u8 {
        (self.mosaic >> 4) + 1
    }

    /// Sprite name base as a VRAM word address.
    pub fn obj_name_base(&self) -> u16 {
        u16::from(self.obsel & 7) << 13
    }

    /// Distance in words from the first to the second sprite name table.
    pub fn obj_name_gap(&self) -> u16 {
        (u16::from((self.obsel >> 3) & 3) + 1) << 12
    }

    /// Sprite sizes `((small_w, small_h), (large_w, large_h))`.
    pub fn obj_sizes(&self) -> ((u8, u8), (u8, u8)) {
        match self.obsel >> 5 {
            0 => ((8, 8), (16, 16)),
            1 => ((8, 8), (32, 32)),
            2 => ((8, 8), (64, 64)),
            3 => ((16, 16), (32, 32)),
            4 => ((16, 16), (64, 64)),
            5 => ((32, 32), (64, 64)),
            6 => ((16, 32), (32, 64)),
            _ => ((16, 32), (32, 32)),
        }
    }

    /// Window settings of a layer (0..=3 BG1-4, 4 OBJ, 5 colour window):
    /// `(w1_enable, w1_invert, w2_enable, w2_invert)`.
    pub fn window_cfg(&self, layer: usize) -> (bool, bool, bool, bool) {
        let byte = self.wsel[(layer / 2).min(2)];
        let n = if layer & 1 == 0 {
            byte & 0x0F
        } else {
            byte >> 4
        };
        (n & 2 != 0, n & 1 != 0, n & 8 != 0, n & 4 != 0)
    }

    /// Window combination logic of a layer: 0 OR, 1 AND, 2 XOR, 3 XNOR.
    pub fn window_logic(&self, layer: usize) -> u8 {
        match layer {
            0..=3 => (self.wbglog >> (layer * 2)) & 3,
            4 => self.wobjlog & 3,
            _ => (self.wobjlog >> 2) & 3,
        }
    }

    /// Window 1 edges `(left, right)`.
    pub fn window1(&self) -> (u8, u8) {
        (self.wh[0], self.wh[1])
    }

    /// Window 2 edges `(left, right)`.
    pub fn window2(&self) -> (u8, u8) {
        (self.wh[2], self.wh[3])
    }

    /// Layer mask (bits 0-3 BG1-4, bit 4 OBJ) enabled on the main screen.
    pub fn main_layers(&self) -> u8 {
        self.tm & 0x1F
    }

    /// Layer mask enabled on the sub screen.
    pub fn sub_layers(&self) -> u8 {
        self.ts & 0x1F
    }

    /// Layer mask windowed on the main screen.
    pub fn main_window_layers(&self) -> u8 {
        self.tmw & 0x1F
    }

    /// Layer mask windowed on the sub screen.
    pub fn sub_window_layers(&self) -> u8 {
        self.tsw & 0x1F
    }

    /// `CGWSEL` bits 7-6: force-black region (0 never, 1 outside, 2 inside, 3 always).
    pub fn clip_black_mode(&self) -> u8 {
        self.cgwsel >> 6
    }

    /// `CGWSEL` bits 5-4: colour-math prevention region (same coding).
    pub fn prevent_math_mode(&self) -> u8 {
        (self.cgwsel >> 4) & 3
    }

    /// `CGWSEL` bit 1: the sub screen is the colour-math source.
    pub fn math_uses_subscreen(&self) -> bool {
        self.cgwsel & 2 != 0
    }

    /// `CGWSEL` bit 0: direct colour for 256-colour BGs.
    pub fn direct_color(&self) -> bool {
        self.cgwsel & 1 != 0
    }

    /// `CGADSUB` bit 7: subtract instead of add.
    pub fn math_subtract(&self) -> bool {
        self.cgadsub & 0x80 != 0
    }

    /// `CGADSUB` bit 6: halve the result.
    pub fn math_half(&self) -> bool {
        self.cgadsub & 0x40 != 0
    }

    /// `CGADSUB` bits 5-0: layers taking part in colour math (bits 0-3 BG,
    /// bit 4 OBJ, bit 5 backdrop).
    pub fn math_layers(&self) -> u8 {
        self.cgadsub & 0x3F
    }

    /// Fixed colour as BGR555.
    pub fn fixed_color(&self) -> u16 {
        u16::from(self.fixed[0])
            | (u16::from(self.fixed[1]) << 5)
            | (u16::from(self.fixed[2]) << 10)
    }

    /// `SETINI` bit 0: screen interlace.
    pub fn interlace(&self) -> bool {
        self.setini & 1 != 0
    }

    /// `SETINI` bit 1: sprite interlace.
    pub fn obj_interlace(&self) -> bool {
        self.setini & 2 != 0
    }

    /// `SETINI` bit 2: 239-line overscan.
    pub fn overscan(&self) -> bool {
        self.setini & 4 != 0
    }

    /// `SETINI` bit 3: pseudo hi-res.
    pub fn pseudo_hires(&self) -> bool {
        self.setini & 8 != 0
    }

    /// `SETINI` bit 6: mode 7 EXTBG.
    pub fn extbg(&self) -> bool {
        self.setini & 0x40 != 0
    }

    /// True in modes 5 and 6 (512-pixel BG lines).
    pub fn hires_mode(&self) -> bool {
        matches!(self.mode(), 5 | 6)
    }
}
