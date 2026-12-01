//! CPU I/O registers `$4016-$4017` and `$4200-$421F` (F9.7).

mod joypad;
mod regs;
mod state;
#[cfg(test)]
mod tests_io;
#[cfg(test)]
mod tests_irq;

/// MCLK the automatic joypad read keeps `HVBJOY` bit 0 set.
const AUTO_READ_MCLK: u32 = 4224;

/// CPU-side I/O registers and the interrupt/joypad state they drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuIo {
    nmitimen: u8,
    wrio: u8,
    wrmpya: u8,
    wrdiv: u16,
    htime: u16,
    vtime: u16,
    mdmaen: u8,
    hdmaen: u8,
    memsel: u8,
    rddiv: u16,
    rdmpy: u16,
    rdnmi: bool,
    timeup: bool,
    irq_fired_line: bool,
    nmi_edge: bool,
    vblank: bool,
    hblank: bool,
    hv_latch_request: bool,
    auto_busy: u32,
    joypads: [u16; 2],
    auto_joy: [u16; 2],
    strobe: bool,
    latched: [u16; 2],
    shift: [u8; 2],
}

impl Default for CpuIo {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuIo {
    /// Creates the power-on state.
    pub fn new() -> Self {
        Self {
            nmitimen: 0,
            wrio: 0xFF,
            wrmpya: 0xFF,
            wrdiv: 0xFFFF,
            htime: 0x1FF,
            vtime: 0x1FF,
            mdmaen: 0,
            hdmaen: 0,
            memsel: 0,
            rddiv: 0,
            rdmpy: 0,
            rdnmi: false,
            timeup: false,
            irq_fired_line: false,
            nmi_edge: false,
            vblank: false,
            hblank: false,
            hv_latch_request: false,
            auto_busy: 0,
            joypads: [0; 2],
            auto_joy: [0; 2],
            strobe: false,
            latched: [0; 2],
            shift: [0; 2],
        }
    }

    /// Returns and clears the pending general-purpose DMA mask (`$420B`).
    pub fn take_mdmaen(&mut self) -> u8 {
        std::mem::take(&mut self.mdmaen)
    }

    /// HDMA channel mask (`$420C`).
    pub fn hdmaen(&self) -> u8 {
        self.hdmaen
    }

    /// True when `MEMSEL` selects fast (6 MCLK) ROM access.
    pub fn fast_rom(&self) -> bool {
        self.memsel & 1 != 0
    }

    /// Returns and clears the request to latch the H/V counters
    /// (`$4201` bit 7 falling from 1 to 0).
    pub fn take_hv_latch_request(&mut self) -> bool {
        std::mem::take(&mut self.hv_latch_request)
    }

    /// Sets the H-blank flag shown in `$4212`.
    pub fn set_hblank(&mut self, on: bool) {
        self.hblank = on;
    }

    /// True while the V-blank flag of `$4212` is set.
    pub fn in_vblank(&self) -> bool {
        self.vblank
    }

    /// Current state of the programmable I/O port (`$4201`).
    pub fn wrio(&self) -> u8 {
        self.wrio
    }

    /// Sets the pressed buttons of both pads (bit 15 = B ... bit 4 = R).
    pub fn set_joypads(&mut self, pads: [u16; 2]) {
        self.joypads = pads;
    }

    /// Returns true once per NMI edge and clears it.
    pub fn nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge)
    }

    /// Level-triggered IRQ line (`TIMEUP` flag).
    pub fn irq_line(&self) -> bool {
        self.timeup
    }

    /// Called at the start of line `v`. Handles V-blank, NMI and auto-read.
    pub fn on_line(&mut self, v: u16, vblank_line: u16) {
        self.irq_fired_line = false;
        self.hblank = false;
        if v == vblank_line {
            self.vblank = true;
            self.rdnmi = true;
            if self.nmitimen & 0x80 != 0 {
                self.nmi_edge = true;
            }
            if self.nmitimen & 1 != 0 {
                self.auto_joy = self.joypads;
                self.auto_busy = AUTO_READ_MCLK;
            }
        } else if v == 0 {
            self.vblank = false;
            self.rdnmi = false;
        }
    }

    /// Checks the timer IRQ for a CPU step that moved H from `h_before` to
    /// `h_after` (0-340, same line `v`). Fires at most once per line and
    /// returns true when the flag was newly set.
    pub fn check_irq(&mut self, h_before: u16, h_after: u16, v: u16) -> bool {
        let mode = (self.nmitimen >> 4) & 3;
        if mode == 0 || self.irq_fired_line {
            return false;
        }
        let v_hit = v == self.vtime;
        let h_hit = (h_before..=h_after).contains(&self.htime);
        let fire = match mode {
            1 => h_hit,
            2 => v_hit,
            _ => v_hit && h_hit,
        };
        if fire {
            self.irq_fired_line = true;
            self.timeup = true;
        }
        fire
    }

    /// Advances the automatic joypad read timer.
    pub fn advance_auto_read(&mut self, mclk: u32) {
        self.auto_busy = self.auto_busy.saturating_sub(mclk);
    }
}
