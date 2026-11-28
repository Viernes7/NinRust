//! Wait-state (cycle) cost of a bus access.

use super::Bus;
use crate::cpu::Access;

const ROM_N: [u32; 4] = [4, 3, 2, 8];
const ROM_S: [[u32; 2]; 3] = [[2, 1], [4, 1], [8, 1]];

impl Bus {
    /// Cycles of an access of 16 (`wide` false) or 32 bits at `addr`.
    pub(super) fn cost(&self, addr: u32, wide: bool, access: Access) -> u32 {
        let units = 1 + u32::from(wide);
        match addr >> 24 {
            0x02 => 3 * units,
            0x05 | 0x06 => units,
            0x08..=0x0D => self.rom_cost(addr, wide, access),
            0x0E | 0x0F => 1 + ROM_N[usize::from(self.waitcnt & 3)],
            _ => 1,
        }
    }

    fn rom_cost(&self, addr: u32, wide: bool, access: Access) -> u32 {
        let region = (((addr >> 24) - 8) >> 1) as usize;
        let n = ROM_N[usize::from(self.waitcnt >> (2 + 3 * region) & 3)];
        let s = ROM_S[region][usize::from(self.waitcnt >> (4 + 3 * region) & 1)];
        let prefetch = self.waitcnt & 0x4000 != 0;
        let one = |acc: Access, a: u32| {
            if acc == Access::Seq && a & 0x1_FFFF != 0 {
                if prefetch { 1 } else { 1 + s }
            } else {
                1 + n
            }
        };
        if wide {
            one(access, addr) + one(Access::Seq, addr.wrapping_add(2))
        } else {
            one(access, addr)
        }
    }
}
