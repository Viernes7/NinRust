//! PPU mode sequencing and the STAT interrupt line.
//!
//! Mode 3 uses a fixed 172-dot length: the SCX%8, window and sprite
//! penalties are not modelled.

/// Dots per scanline.
pub(super) const DOTS_PER_LINE: u32 = 456;
/// Scanlines per frame, including V-blank.
pub(super) const LINES_PER_FRAME: u8 = 154;
/// First V-blank line.
pub(super) const VBLANK_LINE: u8 = 144;
/// Dot at which mode 3 (drawing) starts.
pub(super) const MODE3_START: u32 = 80;
/// Dot at which mode 0 (H-blank) starts.
pub(super) const MODE0_START: u32 = MODE3_START + 172;

/// STAT enable bit: H-blank.
pub(super) const STAT_HBLANK: u8 = 0x08;
/// STAT enable bit: V-blank.
pub(super) const STAT_VBLANK: u8 = 0x10;
/// STAT enable bit: OAM scan.
pub(super) const STAT_OAM: u8 = 0x20;
/// STAT enable bit: LY == LYC.
pub(super) const STAT_LYC: u8 = 0x40;

/// Current PPU mode (value matches STAT bits 0-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    HBlank = 0,
    VBlank = 1,
    OamScan = 2,
    Drawing = 3,
}

impl Mode {
    /// Mode for a position inside the frame.
    pub fn at(ly: u8, dot: u32) -> Self {
        if ly >= VBLANK_LINE {
            Mode::VBlank
        } else if dot < MODE3_START {
            Mode::OamScan
        } else if dot < MODE0_START {
            Mode::Drawing
        } else {
            Mode::HBlank
        }
    }
}

/// Level of the internal STAT line: OR of every enabled condition.
pub(super) fn stat_line(enable: u8, mode: Mode, ly: u8, dot: u32, coincidence: bool) -> bool {
    // Hardware also raises the OAM source for the first dots of line 144.
    let oam = mode == Mode::OamScan || (ly == VBLANK_LINE && dot < 4);
    (mode == Mode::HBlank && enable & STAT_HBLANK != 0)
        || (mode == Mode::VBlank && enable & STAT_VBLANK != 0)
        || (oam && enable & STAT_OAM != 0)
        || (coincidence && enable & STAT_LYC != 0)
}
