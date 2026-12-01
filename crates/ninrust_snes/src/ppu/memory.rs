//! VRAM, CGRAM and OAM with their access ports.

/// Video memories and their address/latch state.
pub struct PpuMemory {
    /// VRAM, 32 Ki 16-bit words.
    pub vram: Box<[u16; 0x8000]>,
    /// CGRAM, 256 BGR555 colours.
    pub cgram: [u16; 256],
    /// OAM, 512 + 32 bytes.
    pub oam: [u8; 544],
    /// `VMADD` word address.
    pub vmadd: u16,
    /// VRAM read prefetch word.
    pub vram_prefetch: u16,
    /// `CGADD` colour index.
    pub cgadd: u8,
    /// CGRAM write latch (low byte).
    pub cg_latch: u8,
    /// CGRAM write phase: false = low byte next.
    pub cg_write_high: bool,
    /// CGRAM read phase: false = low byte next.
    pub cg_read_high: bool,
    /// `OAMADD` reload value (word address, 9 bits).
    pub oam_reload: u16,
    /// OAM priority rotation (`$2103` bit 7).
    pub oam_rotate: bool,
    /// Current OAM byte address (10 bits).
    pub oam_addr: u16,
    /// OAM low-table write latch.
    pub oam_latch: u8,
}

impl Default for PpuMemory {
    fn default() -> Self {
        Self::new()
    }
}

/// Applies the `VMAIN` address remapping (bits 3-2).
fn remap(addr: u16, vmain: u8) -> u16 {
    match (vmain >> 2) & 3 {
        1 => (addr & 0xFF00) | ((addr & 0xE0) >> 5) | ((addr & 0x1F) << 3),
        2 => (addr & 0xFE00) | ((addr & 0x1C0) >> 6) | ((addr & 0x3F) << 3),
        3 => (addr & 0xFC00) | ((addr & 0x380) >> 7) | ((addr & 0x7F) << 3),
        _ => addr,
    }
}

impl PpuMemory {
    /// Creates zeroed video memories.
    pub fn new() -> Self {
        Self {
            vram: Box::new([0; 0x8000]),
            cgram: [0; 256],
            oam: [0; 544],
            vmadd: 0,
            vram_prefetch: 0,
            cgadd: 0,
            cg_latch: 0,
            cg_write_high: false,
            cg_read_high: false,
            oam_reload: 0,
            oam_rotate: false,
            oam_addr: 0,
            oam_latch: 0,
        }
    }

    /// Clears the port state (addresses and latches) but keeps the contents.
    pub fn reset_ports(&mut self) {
        let vram = std::mem::replace(&mut self.vram, Box::new([0; 0x8000]));
        let (cgram, oam) = (self.cgram, self.oam);
        *self = Self::new();
        self.vram = vram;
        self.cgram = cgram;
        self.oam = oam;
    }

    fn vram_index(&self, vmain: u8) -> usize {
        usize::from(remap(self.vmadd, vmain) & 0x7FFF)
    }

    fn vram_step(&mut self, vmain: u8) {
        let step = match vmain & 3 {
            0 => 1,
            1 => 32,
            _ => 128,
        };
        self.vmadd = self.vmadd.wrapping_add(step);
    }

    /// Writes `VMADDL` (`high` = false) or `VMADDH` and reloads the prefetch.
    pub fn write_vmadd(&mut self, high: bool, value: u8, vmain: u8) {
        if high {
            self.vmadd = (self.vmadd & 0x00FF) | (u16::from(value) << 8);
        } else {
            self.vmadd = (self.vmadd & 0xFF00) | u16::from(value);
        }
        self.vram_prefetch = self.vram[self.vram_index(vmain)];
    }

    /// Writes `VMDATAL` (`high` = false) or `VMDATAH`.
    pub fn write_vmdata(&mut self, high: bool, value: u8, vmain: u8) {
        let i = self.vram_index(vmain);
        let word = self.vram[i];
        self.vram[i] = if high {
            (word & 0x00FF) | (u16::from(value) << 8)
        } else {
            (word & 0xFF00) | u16::from(value)
        };
        if (vmain & 0x80 != 0) == high {
            self.vram_step(vmain);
        }
    }

    /// Reads `VMDATALREAD` (`high` = false) or `VMDATAHREAD` through the prefetch.
    pub fn read_vmdata(&mut self, high: bool, vmain: u8) -> u8 {
        let word = self.vram_prefetch;
        if (vmain & 0x80 != 0) == high {
            self.vram_step(vmain);
            self.vram_prefetch = self.vram[self.vram_index(vmain)];
        }
        if high { (word >> 8) as u8 } else { word as u8 }
    }

    /// Writes `OAMADDL` (`high` = false) or `OAMADDH`.
    pub fn write_oamadd(&mut self, high: bool, value: u8) {
        if high {
            self.oam_reload = (self.oam_reload & 0x00FF) | (u16::from(value & 1) << 8);
            self.oam_rotate = value & 0x80 != 0;
        } else {
            self.oam_reload = (self.oam_reload & 0x0100) | u16::from(value);
        }
        self.oam_addr = self.oam_reload << 1;
    }

    /// Reloads the OAM address from `OAMADD` (start of V-blank).
    pub fn reload_oam_addr(&mut self) {
        self.oam_addr = self.oam_reload << 1;
    }

    /// First sprite index in priority order (0 without rotation).
    pub fn oam_first_sprite(&self) -> u8 {
        if self.oam_rotate {
            ((self.oam_reload >> 1) & 0x7F) as u8
        } else {
            0
        }
    }

    fn oam_index(&self) -> usize {
        let a = usize::from(self.oam_addr & 0x3FF);
        if a >= 512 { 512 + (a & 0x1F) } else { a }
    }

    /// Writes `OAMDATA`.
    pub fn write_oamdata(&mut self, value: u8) {
        let i = self.oam_index();
        if i >= 512 {
            self.oam[i] = value;
        } else if self.oam_addr & 1 == 0 {
            self.oam_latch = value;
        } else {
            self.oam[i - 1] = self.oam_latch;
            self.oam[i] = value;
        }
        self.oam_addr = (self.oam_addr + 1) & 0x3FF;
    }

    /// Reads `OAMDATAREAD`.
    pub fn read_oamdata(&mut self) -> u8 {
        let value = self.oam[self.oam_index()];
        self.oam_addr = (self.oam_addr + 1) & 0x3FF;
        value
    }

    /// Writes `CGADD` (resets both CGRAM phases).
    pub fn write_cgadd(&mut self, value: u8) {
        self.cgadd = value;
        self.cg_write_high = false;
        self.cg_read_high = false;
    }

    /// Writes `CGDATA` (low byte, then high byte commits the colour).
    pub fn write_cgdata(&mut self, value: u8) {
        if self.cg_write_high {
            self.cgram[usize::from(self.cgadd)] =
                (u16::from(value & 0x7F) << 8) | u16::from(self.cg_latch);
            self.cgadd = self.cgadd.wrapping_add(1);
        } else {
            self.cg_latch = value;
        }
        self.cg_write_high = !self.cg_write_high;
    }

    /// Reads `CGDATAREAD`; `mdr` supplies bit 7 of the high byte.
    pub fn read_cgdata(&mut self, mdr: u8) -> u8 {
        let word = self.cgram[usize::from(self.cgadd)];
        let out = if self.cg_read_high {
            self.cgadd = self.cgadd.wrapping_add(1);
            ((word >> 8) as u8 & 0x7F) | (mdr & 0x80)
        } else {
            word as u8
        };
        self.cg_read_high = !self.cg_read_high;
        out
    }
}
