//! VRAM, palette RAM and OAM with the 8-bit write quirks of the GBA.

use super::Ppu;

/// VRAM size in bytes.
pub const VRAM_SIZE: usize = 0x18000;
/// Palette RAM size in bytes.
pub const PAL_SIZE: usize = 0x400;
/// OAM size in bytes.
pub const OAM_SIZE: usize = 0x400;

/// Maps a bus address to an index into the 96 KiB VRAM.
pub(super) fn vram_index(addr: u32) -> usize {
    let o = (addr & 0x1_FFFF) as usize;
    if o >= VRAM_SIZE { o - 0x8000 } else { o }
}

fn rd16(m: &[u8], i: usize) -> u16 {
    let i = i & !1;
    u16::from_le_bytes([m[i], m[i + 1]])
}

fn wr16(m: &mut [u8], i: usize, v: u16) {
    let i = i & !1;
    let b = v.to_le_bytes();
    m[i] = b[0];
    m[i + 1] = b[1];
}

fn rd32(m: &[u8], i: usize) -> u32 {
    let i = i & !3;
    u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]])
}

fn wr32(m: &mut [u8], i: usize, v: u32) {
    let i = i & !3;
    m[i..i + 4].copy_from_slice(&v.to_le_bytes());
}

impl Ppu {
    /// Raw VRAM contents (96 KiB).
    pub fn vram(&self) -> &[u8] {
        &self.vram
    }

    /// Raw palette RAM contents (1 KiB).
    pub fn palette(&self) -> &[u8] {
        &self.pal
    }

    /// Raw OAM contents (1 KiB).
    pub fn oam(&self) -> &[u8] {
        &self.oam
    }

    /// Reads a VRAM byte.
    pub fn vram_read8(&self, addr: u32) -> u8 {
        self.vram[vram_index(addr)]
    }

    /// Reads an aligned VRAM halfword.
    pub fn vram_read16(&self, addr: u32) -> u16 {
        rd16(&self.vram, vram_index(addr))
    }

    /// Reads an aligned VRAM word.
    pub fn vram_read32(&self, addr: u32) -> u32 {
        rd32(&self.vram, vram_index(addr))
    }

    /// Writes a VRAM byte: duplicated into the halfword in the BG area,
    /// ignored in the OBJ area.
    pub fn vram_write8(&mut self, addr: u32, v: u8) {
        let i = vram_index(addr);
        let limit = if self.dispcnt() & 7 >= 3 {
            0x14000
        } else {
            0x10000
        };
        if i < limit {
            wr16(&mut self.vram, i, u16::from_le_bytes([v, v]));
        }
    }

    /// Writes an aligned VRAM halfword.
    pub fn vram_write16(&mut self, addr: u32, v: u16) {
        wr16(&mut self.vram, vram_index(addr), v);
    }

    /// Writes an aligned VRAM word.
    pub fn vram_write32(&mut self, addr: u32, v: u32) {
        wr32(&mut self.vram, vram_index(addr), v);
    }

    /// Reads a palette byte.
    pub fn pal_read8(&self, addr: u32) -> u8 {
        self.pal[(addr & 0x3FF) as usize]
    }

    /// Reads an aligned palette halfword.
    pub fn pal_read16(&self, addr: u32) -> u16 {
        rd16(&self.pal, (addr & 0x3FF) as usize)
    }

    /// Reads an aligned palette word.
    pub fn pal_read32(&self, addr: u32) -> u32 {
        rd32(&self.pal, (addr & 0x3FF) as usize)
    }

    /// Writes a palette byte (duplicated into the halfword).
    pub fn pal_write8(&mut self, addr: u32, v: u8) {
        wr16(
            &mut self.pal,
            (addr & 0x3FF) as usize,
            u16::from_le_bytes([v, v]),
        );
    }

    /// Writes an aligned palette halfword.
    pub fn pal_write16(&mut self, addr: u32, v: u16) {
        wr16(&mut self.pal, (addr & 0x3FF) as usize, v);
    }

    /// Writes an aligned palette word.
    pub fn pal_write32(&mut self, addr: u32, v: u32) {
        wr32(&mut self.pal, (addr & 0x3FF) as usize, v);
    }

    /// Reads an OAM byte.
    pub fn oam_read8(&self, addr: u32) -> u8 {
        self.oam[(addr & 0x3FF) as usize]
    }

    /// Reads an aligned OAM halfword.
    pub fn oam_read16(&self, addr: u32) -> u16 {
        rd16(&self.oam, (addr & 0x3FF) as usize)
    }

    /// Reads an aligned OAM word.
    pub fn oam_read32(&self, addr: u32) -> u32 {
        rd32(&self.oam, (addr & 0x3FF) as usize)
    }

    /// 8-bit OAM writes are ignored by the hardware.
    pub fn oam_write8(&mut self, _addr: u32, _v: u8) {}

    /// Writes an aligned OAM halfword.
    pub fn oam_write16(&mut self, addr: u32, v: u16) {
        wr16(&mut self.oam, (addr & 0x3FF) as usize, v);
    }

    /// Writes an aligned OAM word.
    pub fn oam_write32(&mut self, addr: u32, v: u32) {
        wr32(&mut self.oam, (addr & 0x3FF) as usize, v);
    }
}
