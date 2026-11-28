//! Register file access, banking and flag helpers.

use super::psr::{FLAG_C, FLAG_N, FLAG_T, FLAG_V, FLAG_Z, Mode, bank_index};
use super::{Access, Cpu};

impl Cpu {
    /// Power-on state: SVC mode, IRQ/FIQ masked, ARM, pc 0.
    pub fn new() -> Self {
        Cpu {
            regs: [0; 16],
            cpsr: 0xD3,
            spsr: [0; 6],
            bank13: [0; 6],
            bank14: [0; 6],
            alt_r8_12: [0; 5],
            pipe: [0; 2],
            pipeline_valid: false,
            next_fetch: Access::NonSeq,
            hle_swi: true,
        }
    }

    /// State left by the BIOS when it jumps to the cartridge.
    pub fn boot_to_rom(&mut self, entry: u32) {
        *self = Cpu::new();
        self.cpsr = 0x1F;
        self.regs[13] = 0x0300_7F00;
        self.bank13[bank_index(0x12)] = 0x0300_7FA0;
        self.bank13[bank_index(0x13)] = 0x0300_7FE0;
        self.set_pc_arm(entry);
    }

    /// Switch the mode bits, swapping banked registers.
    pub(crate) fn switch_mode(&mut self, new: u32) {
        let old = self.cpsr & 0x1F;
        let (oi, ni) = (bank_index(old), bank_index(new));
        if oi != ni {
            self.bank13[oi] = self.regs[13];
            self.bank14[oi] = self.regs[14];
            self.regs[13] = self.bank13[ni];
            self.regs[14] = self.bank14[ni];
        }
        if (old == 0x11) != (new & 0x1F == 0x11) {
            for i in 0..5 {
                std::mem::swap(&mut self.regs[8 + i], &mut self.alt_r8_12[i]);
            }
        }
        self.cpsr = (self.cpsr & !0x1F) | (new & 0x1F);
    }

    /// Register `n` of the current mode; r15 is the visible pc (+8 ARM / +4 Thumb).
    pub fn reg(&self, n: usize) -> u32 {
        if n == 15 && !self.pipeline_valid {
            self.regs[15].wrapping_add(2 * self.width())
        } else {
            self.regs[n & 15]
        }
    }

    /// Write register `n`; n = 15 branches (aligned to the current state).
    pub fn set_reg(&mut self, n: usize, v: u32) {
        if n & 15 == 15 {
            self.write_pc(v);
        } else {
            self.regs[n & 15] = v;
        }
    }

    /// Current program status register.
    pub fn cpsr(&self) -> u32 {
        self.cpsr
    }

    /// Replace CPSR entirely (including T), switching register banks.
    pub fn set_cpsr(&mut self, v: u32) {
        self.switch_mode(v);
        self.cpsr = v;
    }

    /// Saved PSR of the current mode (CPSR in User/System, which have none).
    pub fn spsr(&self) -> u32 {
        match bank_index(self.cpsr) {
            0 => self.cpsr,
            i => self.spsr[i],
        }
    }

    /// Write the SPSR of the current mode (ignored in User/System).
    pub fn set_spsr(&mut self, v: u32) {
        let i = bank_index(self.cpsr);
        if i != 0 {
            self.spsr[i] = v;
        }
    }

    /// Current mode (invalid bit patterns report System).
    pub fn mode(&self) -> Mode {
        Mode::from_bits(self.cpsr).unwrap_or(Mode::Sys)
    }

    /// True in Thumb state.
    pub fn in_thumb(&self) -> bool {
        self.cpsr & FLAG_T != 0
    }

    /// Branch to `addr` in ARM state.
    pub fn set_pc_arm(&mut self, addr: u32) {
        self.cpsr &= !FLAG_T;
        self.write_pc(addr);
    }

    /// Branch to `addr` in Thumb state.
    pub fn set_pc_thumb(&mut self, addr: u32) {
        self.cpsr |= FLAG_T;
        self.write_pc(addr);
    }

    /// Address of the instruction that runs next (or is running).
    pub fn executing_pc(&self) -> u32 {
        if self.pipeline_valid {
            self.regs[15].wrapping_sub(2 * self.width())
        } else {
            self.regs[15]
        }
    }

    /// Alias of [`Cpu::executing_pc`].
    pub fn pc(&self) -> u32 {
        self.executing_pc()
    }

    /// Register `n` of the User bank (for LDM/STM with the S bit).
    pub(crate) fn user_reg(&self, n: usize) -> u32 {
        match (n, self.cpsr & 0x1F) {
            (8..=12, 0x11) => self.alt_r8_12[n - 8],
            (13 | 14, m) if bank_index(m) != 0 => {
                if n == 13 {
                    self.bank13[0]
                } else {
                    self.bank14[0]
                }
            }
            _ => self.regs[n],
        }
    }

    /// Write register `n` of the User bank.
    pub(crate) fn set_user_reg(&mut self, n: usize, v: u32) {
        match (n, self.cpsr & 0x1F) {
            (8..=12, 0x11) => self.alt_r8_12[n - 8] = v,
            (13, m) if bank_index(m) != 0 => self.bank13[0] = v,
            (14, m) if bank_index(m) != 0 => self.bank14[0] = v,
            _ => self.regs[n] = v,
        }
    }

    /// CPSR <- SPSR when the mode has one.
    pub(crate) fn restore_spsr(&mut self) {
        let i = bank_index(self.cpsr);
        if i != 0 {
            let v = self.spsr[i];
            self.set_cpsr(v);
        }
    }

    pub(crate) fn flag_c(&self) -> bool {
        self.cpsr & FLAG_C != 0
    }

    pub(crate) fn set_nz(&mut self, v: u32) {
        self.cpsr =
            (self.cpsr & !(FLAG_N | FLAG_Z)) | (v & FLAG_N) | if v == 0 { FLAG_Z } else { 0 };
    }

    pub(crate) fn set_c(&mut self, c: bool) {
        self.cpsr = (self.cpsr & !FLAG_C) | if c { FLAG_C } else { 0 };
    }

    pub(crate) fn set_v(&mut self, v: bool) {
        self.cpsr = (self.cpsr & !FLAG_V) | if v { FLAG_V } else { 0 };
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Cpu::new()
    }
}
