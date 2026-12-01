//! Echo buffer in ARAM with the 8-tap FIR filter.

use super::gauss::clamp16;

/// Echo unit state.
#[derive(Clone, Default)]
pub(crate) struct Echo {
    /// Byte offset inside the echo buffer.
    pub pos: u16,
    /// Buffer length in bytes (latched when the offset wraps).
    pub len: u16,
    /// FIR history, `[left, right]`, 15-bit samples.
    pub hist: [[i32; 2]; 8],
    /// Index of the oldest history entry.
    pub head: u8,
}

impl Echo {
    /// Processes one sample. `input` is the voice mix routed to the echo
    /// (EON). Returns the FIR output `[left, right]` (16-bit range).
    pub fn process(
        &mut self,
        regs: &[u8; 128],
        aram: &mut [u8; 0x10000],
        input: [i32; 2],
    ) -> [i32; 2] {
        if self.pos == 0 {
            let edl = u16::from(regs[0x7D] & 15);
            self.len = if edl == 0 { 4 } else { edl << 11 };
        }
        let base = u16::from(regs[0x6D]) << 8;
        let addr = base.wrapping_add(self.pos);
        let mut raw = [0i32; 2];
        for (ch, slot) in raw.iter_mut().enumerate() {
            let a = addr.wrapping_add(ch as u16 * 2);
            let lo = aram[usize::from(a)];
            let hi = aram[usize::from(a.wrapping_add(1))];
            *slot = i32::from(i16::from_le_bytes([lo, hi]));
        }
        let head = usize::from(self.head);
        self.hist[head] = [raw[0] >> 1, raw[1] >> 1];
        self.head = ((head + 1) & 7) as u8;
        let mut fir = [0i32; 2];
        for (ch, out) in fir.iter_mut().enumerate() {
            let mut sum = 0i32;
            for k in 0..8 {
                let c = i32::from(regs[0x0F + 0x10 * k] as i8);
                sum += (self.hist[(usize::from(self.head) + k) & 7][ch] * c) >> 6;
            }
            *out = clamp16(sum);
        }
        if regs[0x6C] & 0x20 == 0 {
            let efb = i32::from(regs[0x0D] as i8);
            for ch in 0..2 {
                let v = clamp16(input[ch] + ((fir[ch] * efb) >> 7)) & !1;
                let a = addr.wrapping_add(ch as u16 * 2);
                let b = (v as i16).to_le_bytes();
                aram[usize::from(a)] = b[0];
                aram[usize::from(a.wrapping_add(1))] = b[1];
            }
        }
        self.pos = self.pos.wrapping_add(4);
        if self.pos >= self.len {
            self.pos = 0;
        }
        fir
    }
}
