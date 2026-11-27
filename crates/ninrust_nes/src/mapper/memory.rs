//! Cartridge memory shared by every mapper: PRG ROM, CHR ROM/RAM, PRG RAM
//! and the console's nametable VRAM (CIRAM, sized 4 KiB for four-screen).
//!
//! Bank helpers wrap the bank number with `%` over the number of banks that
//! fit, so non-power-of-two images (for example 152 KiB of CHR) never index
//! out of range.

/// Size of the nametable VRAM buffer (four-screen capable).
pub const CIRAM_SIZE: usize = 0x1000;

/// All memory a mapper can switch between.
#[derive(Debug, Clone)]
pub struct CartMemory {
    /// PRG ROM.
    pub prg_rom: Box<[u8]>,
    /// CHR ROM, or CHR RAM when `chr_is_ram`.
    pub chr: Vec<u8>,
    /// Whether `chr` is writable RAM.
    pub chr_is_ram: bool,
    /// PRG RAM (work RAM, battery-backed when the header says so).
    pub prg_ram: Vec<u8>,
    /// Nametable VRAM (2 KiB used unless four-screen or mapper RAM).
    pub ciram: Vec<u8>,
    /// Set by [`CartMemory::prg_ram_write`]; consumed by the cartridge.
    pub prg_ram_dirty: bool,
}

impl CartMemory {
    /// Builds the memory block; `chr` empty means `chr_ram_len` bytes of CHR RAM.
    pub fn new(prg_rom: &[u8], chr: &[u8], chr_ram_len: usize, prg_ram_len: usize) -> Self {
        let chr_is_ram = chr.is_empty();
        Self {
            prg_rom: prg_rom.into(),
            chr: if chr_is_ram {
                vec![0; chr_ram_len]
            } else {
                chr.to_vec()
            },
            chr_is_ram,
            prg_ram: vec![0; prg_ram_len],
            ciram: vec![0; CIRAM_SIZE],
            prg_ram_dirty: false,
        }
    }

    /// Number of PRG ROM banks of `bank_size` bytes (at least 1).
    pub fn prg_banks(&self, bank_size: usize) -> usize {
        bank_count(self.prg_rom.len(), bank_size)
    }

    /// Number of CHR banks of `bank_size` bytes (at least 1).
    pub fn chr_banks(&self, bank_size: usize) -> usize {
        bank_count(self.chr.len(), bank_size)
    }

    /// Reads PRG ROM byte `offset` of bank `bank` (bank wraps).
    pub fn prg_read(&self, bank_size: usize, bank: usize, offset: usize) -> u8 {
        read_banked(&self.prg_rom, bank_size, bank, offset)
    }

    /// Reads CHR byte `offset` of bank `bank` (bank wraps).
    pub fn chr_read(&self, bank_size: usize, bank: usize, offset: usize) -> u8 {
        read_banked(&self.chr, bank_size, bank, offset)
    }

    /// Writes CHR byte `offset` of bank `bank`; ignored for CHR ROM.
    pub fn chr_write(&mut self, bank_size: usize, bank: usize, offset: usize, value: u8) {
        if !self.chr_is_ram {
            return;
        }
        if let Some(i) = banked_index(self.chr.len(), bank_size, bank, offset) {
            if let Some(slot) = self.chr.get_mut(i) {
                *slot = value;
            }
        }
    }

    /// Reads PRG RAM at `offset` (wraps over its size); `None` without RAM.
    pub fn prg_ram_read(&self, offset: usize) -> Option<u8> {
        let len = self.prg_ram.len();
        if len == 0 {
            return None;
        }
        self.prg_ram.get(offset % len).copied()
    }

    /// Writes PRG RAM at `offset` (wraps) and marks it dirty.
    pub fn prg_ram_write(&mut self, offset: usize, value: u8) {
        let len = self.prg_ram.len();
        if len == 0 {
            return;
        }
        if let Some(slot) = self.prg_ram.get_mut(offset % len) {
            *slot = value;
            self.prg_ram_dirty = true;
        }
    }
}

fn bank_count(len: usize, bank_size: usize) -> usize {
    if bank_size == 0 {
        return 1;
    }
    (len / bank_size).max(1)
}

fn banked_index(len: usize, bank_size: usize, bank: usize, offset: usize) -> Option<usize> {
    if len == 0 || bank_size == 0 {
        return None;
    }
    let bank = bank % bank_count(len, bank_size);
    Some((bank * bank_size + offset % bank_size) % len)
}

fn read_banked(data: &[u8], bank_size: usize, bank: usize, offset: usize) -> u8 {
    banked_index(data.len(), bank_size, bank, offset)
        .and_then(|i| data.get(i).copied())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> CartMemory {
        let prg: Vec<u8> = (0..0x8000u32).map(|i| (i / 0x4000) as u8).collect();
        CartMemory::new(&prg, &[], 0x2000, 0x2000)
    }

    #[test]
    fn prg_banks_wrap() {
        let m = memory();
        assert_eq!(m.prg_banks(0x4000), 2);
        assert_eq!(m.prg_read(0x4000, 1, 0), 1);
        assert_eq!(m.prg_read(0x4000, 3, 0), 1);
    }

    #[test]
    fn chr_ram_is_writable_and_rom_is_not() {
        let mut m = memory();
        m.chr_write(0x400, 2, 5, 0xAB);
        assert_eq!(m.chr_read(0x400, 2, 5), 0xAB);
        let mut rom = CartMemory::new(&[0; 0x4000], &[7; 0x2000], 0, 0);
        rom.chr_write(0x400, 0, 0, 1);
        assert_eq!(rom.chr_read(0x400, 0, 0), 7);
    }

    #[test]
    fn non_power_of_two_chr_wraps_safely() {
        let m = CartMemory::new(&[0; 0x4000], &[1; 152 * 1024], 0, 0);
        assert_eq!(m.chr_banks(0x400), 152);
        assert_eq!(m.chr_read(0x400, 200, 0x3FF), 1);
    }

    #[test]
    fn prg_ram_marks_dirty() {
        let mut m = memory();
        assert!(!m.prg_ram_dirty);
        m.prg_ram_write(0x10, 9);
        assert_eq!(m.prg_ram_read(0x10), Some(9));
        assert!(m.prg_ram_dirty);
        let none = CartMemory::new(&[0; 0x4000], &[0; 0x2000], 0, 0);
        assert_eq!(none.prg_ram_read(0), None);
    }
}
