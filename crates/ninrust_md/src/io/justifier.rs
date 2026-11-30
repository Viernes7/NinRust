//! Konami Justifier light gun on controller port 2 (decision R12).
//!
//! Only the blue gun is emulated. The pin layout follows the documentation
//! summarised in `03_audio_cart_io_2.md` section 7: DATA0 = trigger, DATA1 =
//! Start (both active low, only visible while TH is driven low), DATA2/3 low,
//! TH = light sensor when it is an input, TR = gun select (low = blue). With TH
//! driven high the port returns a detection value (low nibble 0000). The pink
//! gun is never connected: when it is selected the port reads as "nothing
//! pressed".

use ninrust_core::CoreResult;
use ninrust_core::state_format::{StateReader, StateWriter};

/// Product numbers (header offset 0x180) of the games that use the gun.
pub const JUSTIFIER_PRODUCTS: [&str; 2] = ["T-95096", "T-95136"];
/// Overseas title prefix shared by Lethal Enforcers and its sequel.
pub const JUSTIFIER_TITLE: &str = "LETHAL ENFORCERS";

/// True when the header identifies a Justifier game. Spaces and the product
/// suffix (`-00`, ` -FF`) are ignored.
pub fn is_justifier_game(product_code: &str, overseas_title: &str) -> bool {
    let code: String = product_code
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    JUSTIFIER_PRODUCTS.iter().any(|p| code.contains(p))
        || overseas_title.trim_start().starts_with(JUSTIFIER_TITLE)
}

/// State of the blue Justifier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Justifier {
    pub(crate) trigger: bool,
    pub(crate) start: bool,
    /// The light sensor currently sees the beam (TH pulled low).
    pub(crate) th_low: bool,
}

impl Justifier {
    /// Creates a gun with nothing pressed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the trigger and Start buttons.
    pub fn set_buttons(&mut self, trigger: bool, start: bool) {
        self.trigger = trigger;
        self.start = start;
    }

    /// Drives the light sensor (TH low while the beam crosses the target).
    pub fn set_sensor(&mut self, seen: bool) {
        self.th_low = seen;
    }

    /// True when the TR output (data bit 5) selects the blue gun: low selects
    /// the blue gun, high the pink one. A TR pin configured as an input reads
    /// as low, so the blue gun stays selected.
    pub fn blue_selected(data: u8, ctrl: u8) -> bool {
        data & ctrl & 0x20 == 0
    }

    /// Reads the data register of the port.
    ///
    /// The result depends on the TH level written by the game (see the
    /// Genesis Plus GX and Ben Ryves descriptions in the F8.11c report):
    /// * TH high: a detection read, low nibble 0000 (together with the TH low
    ///   read it forms the Justifier id `%0001`) and TL/TR pins high.
    /// * TH low: DATA0 = trigger, DATA1 = Start (active low, only for the
    ///   selected gun; the unconnected pink gun reads released), DATA2/3 low.
    ///
    /// Bit 6 returns the light sensor pin when TH is an input.
    pub fn read_data(&self, data: u8, ctrl: u8) -> u8 {
        // The adaptor selects the detection read from the TH level written by
        // the game, even while TH is configured as an input (the game then
        // only samples the sensor on bit 6).
        let th_high = data & 0x40 != 0;
        let th_pin = if ctrl & 0x40 != 0 {
            th_high
        } else {
            !self.th_low
        };
        let low_nibble = if th_high {
            0
        } else {
            let blue = Self::blue_selected(data, ctrl);
            let trigger = u8::from(!(blue && self.trigger));
            let start = u8::from(!(blue && self.start)) << 1;
            start | trigger
        };
        let pins = 0x20 | u8::from(th_pin) << 6 | low_nibble;
        ((data & ctrl) | (pins & !ctrl)) & 0x7F
    }

    /// Serialises the gun.
    pub fn save_state(&self, w: &mut StateWriter) {
        w.write_bool(self.trigger);
        w.write_bool(self.start);
        w.write_bool(self.th_low);
    }

    /// Restores the gun.
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.trigger = r.read_bool()?;
        self.start = r.read_bool()?;
        self.th_low = r.read_bool()?;
        Ok(())
    }
}
