//! CGB-only PPU registers: VBK (0xFF4F) and the colour palette ports
//! (0xFF68-0xFF6B).

use super::Ppu;
use super::modes::Mode;

const PAL_INDEX_MASK: u8 = 0x3F;
const PAL_AUTO_INCREMENT: u8 = 0x80;

impl Ppu {
    /// Reads a CGB register; 0xFF in DMG mode.
    pub(super) fn cgb_read_register(&self, addr: u16) -> u8 {
        if !self.model.is_cgb() {
            return 0xFF;
        }
        match addr {
            0xFF4F => 0xFE | self.vram_bank,
            0xFF68 => self.bcps | 0x40,
            0xFF6A => self.ocps | 0x40,
            0xFF69 | 0xFF6B => {
                if self.mode() == Mode::Drawing {
                    return 0xFF;
                }
                let (ram, spec) = self.palette_port(addr);
                ram.get(usize::from(spec & PAL_INDEX_MASK))
                    .copied()
                    .unwrap_or(0xFF)
            }
            _ => 0xFF,
        }
    }

    /// Writes a CGB register; ignored in DMG mode.
    pub(super) fn cgb_write_register(&mut self, addr: u16, value: u8) {
        if !self.model.is_cgb() {
            return;
        }
        match addr {
            0xFF4F => self.vram_bank = value & 1,
            0xFF68 => self.bcps = value & 0xBF,
            0xFF6A => self.ocps = value & 0xBF,
            0xFF69 | 0xFF6B => self.write_palette_data(addr, value),
            _ => {}
        }
    }

    fn palette_port(&self, data_addr: u16) -> (&[u8], u8) {
        if data_addr == 0xFF69 {
            (&self.bg_pal, self.bcps)
        } else {
            (&self.obj_pal, self.ocps)
        }
    }

    fn write_palette_data(&mut self, addr: u16, value: u8) {
        let blocked = self.mode() == Mode::Drawing;
        let (ram, spec) = if addr == 0xFF69 {
            (&mut self.bg_pal, &mut self.bcps)
        } else {
            (&mut self.obj_pal, &mut self.ocps)
        };
        let index = *spec & PAL_INDEX_MASK;
        if !blocked && let Some(b) = ram.get_mut(usize::from(index)) {
            *b = value;
        }
        if *spec & PAL_AUTO_INCREMENT != 0 {
            *spec = PAL_AUTO_INCREMENT | (index.wrapping_add(1) & PAL_INDEX_MASK);
        }
    }
}
