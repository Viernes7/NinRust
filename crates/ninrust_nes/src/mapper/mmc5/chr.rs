//! CHR bank selection (sets A/B, extended attributes, split screen).

use super::Mmc5;
use crate::mapper::memory::CartMemory;
use crate::ppu::bus::FetchKind;

impl Mmc5 {
    /// 1 KiB CHR bank for pattern address `addr` using set A or B.
    fn chr_bank_1k(&self, addr: u16, use_b: bool) -> usize {
        let slot = usize::from((addr >> 10) & 7);
        let n = 1usize << (3 - (self.chr_mode & 3));
        if use_b {
            let s = slot & 3;
            let reg = self.chr_b.get((s | (n - 1)) & 3).copied().unwrap_or(0);
            usize::from(reg) * n + (s & (n - 1))
        } else {
            let reg = self.chr_a.get(slot | (n - 1)).copied().unwrap_or(0);
            usize::from(reg) * n + (slot & (n - 1))
        }
    }

    fn upper_bits(&self) -> usize {
        usize::from(self.chr_upper & 3) << 6
    }

    /// True once any $5128-$512B register holds a non-zero value.
    pub(super) fn set_b_loaded(&self) -> bool {
        self.chr_b.iter().any(|&v| v != 0)
    }

    /// Whether a pattern fetch of `kind` reads CHR set B ($5128-$512B).
    ///
    /// With 8x16 sprites the hardware rule applies: background uses B,
    /// sprites use A, and $2007 accesses use the set written last.
    ///
    /// With 8x8 sprites real hardware uses set A for rendering. This
    /// emulator instead lets every fetch (background, sprite, $2007)
    /// follow the last-written set, like FCEUX. That is an
    /// emulator-compatibility choice, not documented hardware behaviour:
    /// some homebrew developed on such emulators writes only the B set
    /// and expects the background to use it.
    ///
    /// On top of that, with 8x8 sprites a background fetch (one that is not
    /// served by extended attributes or the vertical split, which are
    /// handled in `read_pattern`) reads set B as soon as the B set has been
    /// loaded, i.e. any of $5128-$512B is non-zero (they are zero at power
    /// on). This is a compatibility heuristic for "Rom City Rampage", whose
    /// text font lives in set B while the game keeps rewriting set A every
    /// frame; it is NOT hardware behaviour. Sprites and $2007 accesses keep
    /// following the last-written set. Only saved fields are inspected.
    fn uses_set_b(&self, kind: FetchKind) -> bool {
        if !self.sprites_16 {
            if kind == FetchKind::Background && self.set_b_loaded() {
                return true;
            }
            return self.last_set_b;
        }
        match kind {
            FetchKind::Background => true,
            FetchKind::Sprite => false,
            FetchKind::Cpu => self.last_set_b,
        }
    }

    pub(super) fn read_pattern(&mut self, mem: &mut CartMemory, addr: u16, kind: FetchKind) -> u8 {
        let addr = addr & 0x1FFF;
        if kind == FetchKind::Background {
            if self.split_active {
                let bank = usize::from(self.split_bank) | self.upper_bits();
                let off = usize::from((addr & 0x0FF8) | u16::from(self.split_fine_y));
                return mem.chr_read(0x1000, bank, off);
            }
            if self.ext_active {
                let bank = usize::from(self.ext_byte & 0x3F) | self.upper_bits();
                return mem.chr_read(0x1000, bank, usize::from(addr & 0x0FFF));
            }
        }
        let use_b = self.uses_set_b(kind);
        let bank = self.chr_bank_1k(addr, use_b);
        mem.chr_read(0x400, bank, usize::from(addr & 0x3FF))
    }

    pub(super) fn write_pattern(&mut self, mem: &mut CartMemory, addr: u16, value: u8) {
        let addr = addr & 0x1FFF;
        let bank = self.chr_bank_1k(addr, self.last_set_b);
        mem.chr_write(0x400, bank, usize::from(addr & 0x3FF), value);
    }
}
