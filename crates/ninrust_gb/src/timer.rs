//! DIV/TIMA timer with falling-edge detection and delayed overflow reload.

use ninrust_core::{CoreResult, StateReader, StateWriter};

/// Post-boot value of the internal 16-bit counter (DIV reads 0xAB).
const POST_BOOT_COUNTER: u16 = 0xABCC;
/// Counter bit feeding the DIV-APU event (DIV bit 4).
const APU_BIT: u16 = 1 << 12;
/// Counter bit feeding the DIV-APU event in CGB double speed.
const APU_BIT_DOUBLE: u16 = 1 << 13;

/// Outputs of one timer M-cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimerOutput {
    /// TIMA was reloaded this cycle: request the TIMER interrupt.
    pub irq: bool,
    /// The DIV-APU counter bit fell (bit 12, or bit 13 in double speed): the APU frame sequencer must step.
    pub div_apu_event: bool,
}

/// Game Boy timer (registers 0xFF04–0xFF07).
#[derive(Debug, Clone)]
pub struct Timer {
    div_counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    /// TIMA overflowed in the previous M-cycle and awaits its reload.
    overflow_pending: bool,
    /// TIMA was reloaded during the current M-cycle.
    reload_cycle: bool,
    /// Double-speed mode (not part of the save state; the bus restores it).
    double_speed: bool,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer {
    /// Creates a timer in the post-boot DMG state.
    pub fn new() -> Self {
        Self {
            div_counter: POST_BOOT_COUNTER,
            tima: 0,
            tma: 0,
            tac: 0,
            overflow_pending: false,
            reload_cycle: false,
            double_speed: false,
        }
    }

    /// Selects the DIV-APU source: counter bit 12 at normal speed, bit 13 in
    /// CGB double speed (so the APU still steps at 512 Hz real time).
    pub fn set_double_speed(&mut self, on: bool) {
        self.double_speed = on;
    }

    /// Returns the current output of the edge detector (selected bit AND enable).
    fn signal(&self) -> bool {
        let bit: u16 = match self.tac & 3 {
            0 => 1 << 9,
            1 => 1 << 3,
            2 => 1 << 5,
            _ => 1 << 7,
        };
        self.tac & 4 != 0 && self.div_counter & bit != 0
    }

    /// Increments TIMA; on overflow starts the one-cycle reload delay.
    fn increment_tima(&mut self) {
        let (v, overflow) = self.tima.overflowing_add(1);
        self.tima = v;
        if overflow {
            self.overflow_pending = true;
        }
    }

    /// Runs `change` and increments TIMA if the detector signal fell.
    fn with_edge(&mut self, change: impl FnOnce(&mut Self)) {
        let before = self.signal();
        change(self);
        if before && !self.signal() {
            self.increment_tima();
        }
    }

    /// Advances one M-cycle (4 T-cycles).
    pub fn tick(&mut self) -> TimerOutput {
        let mut out = TimerOutput::default();
        self.reload_cycle = false;
        if self.overflow_pending {
            self.overflow_pending = false;
            self.tima = self.tma;
            self.reload_cycle = true;
            out.irq = true;
        }
        let old = self.div_counter;
        self.with_edge(|t| t.div_counter = t.div_counter.wrapping_add(4));
        let apu_bit = if self.double_speed {
            APU_BIT_DOUBLE
        } else {
            APU_BIT
        };
        out.div_apu_event = old & apu_bit != 0 && self.div_counter & apu_bit == 0;
        out
    }

    /// Reads a timer register (0xFF04–0xFF07).
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.div_counter >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            0xFF07 => self.tac | 0xF8,
            _ => 0xFF,
        }
    }

    /// Writes a timer register (0xFF04–0xFF07).
    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0xFF04 => self.with_edge(|t| t.div_counter = 0),
            0xFF05 => {
                // Ignored during the reload cycle; cancels a pending reload.
                if !self.reload_cycle {
                    self.tima = value;
                    self.overflow_pending = false;
                }
            }
            0xFF06 => {
                self.tma = value;
                if self.reload_cycle {
                    self.tima = value;
                }
            }
            0xFF07 => self.with_edge(|t| t.tac = value & 7),
            _ => {}
        }
    }

    /// Serializes the timer state.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_u16(self.div_counter);
        w.write_u8(self.tima);
        w.write_u8(self.tma);
        w.write_u8(self.tac);
        w.write_bool(self.overflow_pending);
        w.write_bool(self.reload_cycle);
    }

    /// Restores the timer state.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.div_counter = r.read_u16()?;
        self.tima = r.read_u8()?;
        self.tma = r.read_u8()?;
        self.tac = r.read_u8()? & 7;
        self.overflow_pending = r.read_bool()?;
        self.reload_cycle = r.read_bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Timer {
        let mut t = Timer::new();
        t.write(0xFF04, 0);
        t
    }

    #[test]
    fn div_increments_every_64_m_cycles() {
        let mut t = fresh();
        for _ in 0..63 {
            t.tick();
        }
        assert_eq!(t.read(0xFF04), 0);
        t.tick();
        assert_eq!(t.read(0xFF04), 1);
    }

    #[test]
    fn div_write_resets() {
        let mut t = Timer::new();
        assert_eq!(t.read(0xFF04), 0xAB);
        t.write(0xFF04, 0x55);
        assert_eq!(t.read(0xFF04), 0);
        assert_eq!(t.read(0xFF07), 0xF8);
    }

    #[test]
    fn tima_frequencies() {
        for (tac, period) in [(4u8, 256u32), (5, 4), (6, 16), (7, 64)] {
            let mut t = fresh();
            t.write(0xFF07, tac);
            for _ in 0..period - 1 {
                t.tick();
            }
            assert_eq!(t.read(0xFF05), 0, "tac {tac}");
            t.tick();
            assert_eq!(t.read(0xFF05), 1, "tac {tac}");
        }
    }

    #[test]
    fn overflow_delay_reload_and_irq() {
        let mut t = fresh();
        t.write(0xFF07, 5);
        t.write(0xFF06, 0x42);
        t.write(0xFF05, 0xFF);
        let mut irq = false;
        for _ in 0..4 {
            irq |= t.tick().irq;
        }
        assert_eq!(t.read(0xFF05), 0);
        assert!(!irq);
        assert!(t.tick().irq);
        assert_eq!(t.read(0xFF05), 0x42);
    }

    #[test]
    fn tima_write_during_delay_cancels_reload() {
        let mut t = fresh();
        t.write(0xFF07, 5);
        t.write(0xFF06, 0x42);
        t.write(0xFF05, 0xFF);
        for _ in 0..4 {
            t.tick();
        }
        t.write(0xFF05, 0x10);
        assert!(!t.tick().irq);
        assert_eq!(t.read(0xFF05), 0x10);
    }

    #[test]
    fn div_write_glitch_increments_tima() {
        let mut t = fresh();
        t.write(0xFF07, 5);
        for _ in 0..2 {
            t.tick();
        }
        // Counter is 8: bit 3 is high; resetting DIV makes it fall.
        t.write(0xFF04, 0);
        assert_eq!(t.read(0xFF05), 1);
    }

    #[test]
    fn div_apu_event_every_2048_m_cycles() {
        let mut t = fresh();
        let mut events = 0;
        let mut first = 0;
        for i in 1..=4096u32 {
            if t.tick().div_apu_event {
                events += 1;
                if first == 0 {
                    first = i;
                }
            }
        }
        assert_eq!(events, 2);
        assert_eq!(first, 2048);
    }

    #[test]
    fn div_apu_event_period_doubles_in_double_speed() {
        for (double, period) in [(false, 2048u32), (true, 4096)] {
            let mut t = fresh();
            t.set_double_speed(double);
            let hits: Vec<u32> = (1..=3 * period)
                .filter(|_| t.tick().div_apu_event)
                .collect();
            assert_eq!(hits.len(), 3, "double {double}");
        }
        let mut t = fresh();
        t.set_double_speed(true);
        let mut last = None;
        let mut gaps = Vec::new();
        for i in 0..20_000u32 {
            if t.tick().div_apu_event {
                if let Some(l) = last {
                    gaps.push(i - l);
                }
                last = Some(i);
            }
        }
        assert!(gaps.iter().all(|&g| g == 4096));
    }
}
