//! Work RAM: 8 KiB on DMG, 32 KiB in eight 4 KiB banks on CGB (SVBK, 0xFF70).

const BANK_SIZE: usize = 0x1000;

/// Work RAM with CGB bank switching of 0xD000-0xDFFF.
#[derive(Debug, Clone)]
pub struct Wram {
    data: Vec<u8>,
    bank: u8,
    cgb: bool,
}

impl Wram {
    /// Creates zeroed work RAM; `cgb` selects 32 KiB with banking.
    pub fn new(cgb: bool) -> Self {
        let size = if cgb { BANK_SIZE * 8 } else { BANK_SIZE * 2 };
        Self {
            data: vec![0; size],
            bank: 1,
            cgb,
        }
    }

    /// Maps 0xC000-0xFDFF (echo included) onto the backing store.
    fn index(&self, addr: u16) -> usize {
        let off = usize::from(addr & 0x1FFF);
        if self.cgb && off >= BANK_SIZE {
            usize::from(self.bank) * BANK_SIZE + (off - BANK_SIZE)
        } else {
            off
        }
    }

    /// Reads a byte from 0xC000-0xFDFF.
    pub fn read(&self, addr: u16) -> u8 {
        self.data.get(self.index(addr)).copied().unwrap_or(0xFF)
    }

    /// Writes a byte to 0xC000-0xFDFF.
    pub fn write(&mut self, addr: u16, value: u8) {
        let i = self.index(addr);
        if let Some(b) = self.data.get_mut(i) {
            *b = value;
        }
    }

    /// SVBK read: `0xF8 | bank` on CGB, 0xFF on DMG.
    pub fn read_svbk(&self) -> u8 {
        if self.cgb { 0xF8 | self.bank } else { 0xFF }
    }

    /// SVBK write: bank 1-7, 0 selects 1; ignored on DMG.
    pub fn write_svbk(&mut self, value: u8) {
        if self.cgb {
            self.set_bank(value);
        }
    }

    /// Current switchable bank (1-7).
    pub fn bank(&self) -> u8 {
        self.bank
    }

    /// Selects the switchable bank (only the low 3 bits count, 0 means 1).
    pub fn set_bank(&mut self, value: u8) {
        self.bank = match value & 7 {
            0 => 1,
            n => n,
        };
    }

    /// Raw contents for save states.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Raw contents for loading save states.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}
