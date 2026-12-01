//! Register read/write decoding for [`CpuIo`].

use super::CpuIo;

/// Version number of the CPU reported in `$4210` bits 3-0.
const CPU_VERSION: u8 = 2;

impl CpuIo {
    /// Reads `$4016`, `$4017` or `$4210-$421F`; undefined bits come from `mdr`.
    pub fn read(&mut self, addr: u16, mdr: u8) -> u8 {
        match addr {
            0x4016 => (mdr & 0xFC) | self.serial_read(0),
            0x4017 => (mdr & 0xFC) | self.serial_read(1),
            0x4210 => {
                let v = (u8::from(self.rdnmi) << 7) | (mdr & 0x70) | CPU_VERSION;
                self.rdnmi = false;
                v
            }
            0x4211 => {
                let v = (u8::from(self.timeup) << 7) | (mdr & 0x7F);
                self.timeup = false;
                v
            }
            0x4212 => {
                (u8::from(self.vblank) << 7)
                    | (u8::from(self.hblank) << 6)
                    | (mdr & 0x3E)
                    | u8::from(self.auto_busy > 0)
            }
            0x4213 => self.wrio,
            0x4214 => self.rddiv as u8,
            0x4215 => (self.rddiv >> 8) as u8,
            0x4216 => self.rdmpy as u8,
            0x4217 => (self.rdmpy >> 8) as u8,
            0x4218..=0x421B => {
                let pad = self.auto_joy[usize::from((addr - 0x4218) >> 1)];
                if addr & 1 == 0 {
                    pad as u8
                } else {
                    (pad >> 8) as u8
                }
            }
            0x421C..=0x421F => 0,
            _ => mdr,
        }
    }

    /// Writes `$4016` or `$4200-$420D`.
    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x4016 => self.strobe_write(value),
            0x4200 => {
                let old = self.nmitimen;
                self.nmitimen = value;
                if old & 0x80 == 0 && value & 0x80 != 0 && self.rdnmi {
                    self.nmi_edge = true;
                }
                if value & 0x30 == 0 {
                    self.timeup = false;
                }
            }
            0x4201 => {
                if self.wrio & 0x80 != 0 && value & 0x80 == 0 {
                    self.hv_latch_request = true;
                }
                self.wrio = value;
            }
            0x4202 => self.wrmpya = value,
            0x4203 => {
                self.rddiv = u16::from(value);
                self.rdmpy = u16::from(self.wrmpya) * u16::from(value);
            }
            0x4204 => self.wrdiv = (self.wrdiv & 0xFF00) | u16::from(value),
            0x4205 => self.wrdiv = (self.wrdiv & 0x00FF) | (u16::from(value) << 8),
            0x4206 => {
                if value == 0 {
                    self.rddiv = 0xFFFF;
                    self.rdmpy = self.wrdiv;
                } else {
                    self.rddiv = self.wrdiv / u16::from(value);
                    self.rdmpy = self.wrdiv % u16::from(value);
                }
            }
            0x4207 => self.htime = (self.htime & 0x100) | u16::from(value),
            0x4208 => self.htime = (self.htime & 0xFF) | (u16::from(value & 1) << 8),
            0x4209 => self.vtime = (self.vtime & 0x100) | u16::from(value),
            0x420A => self.vtime = (self.vtime & 0xFF) | (u16::from(value & 1) << 8),
            0x420B => self.mdmaen = value,
            0x420C => self.hdmaen = value,
            0x420D => self.memsel = value & 1,
            _ => {}
        }
    }
}
