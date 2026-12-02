//! Per-line scheduler: MCLK accumulators keep every chip in step.

use super::{LINE_MCLK, MegaDrive};

/// Longest stretch (MCLK) the 68000 may run before the Z80 is caught up.
const SLICE_MCLK: u32 = LINE_MCLK / 4;
/// Z80 and PSG clock divider relative to MCLK.
const Z80_DIV: u32 = 15;
/// 68000 clock divider relative to MCLK.
const M68K_DIV: u32 = 7;

impl MegaDrive {
    /// Runs frames' worth of lines until the last line of the frame is done.
    pub(crate) fn run_until_frame(&mut self) {
        // Safety net: never loop forever if the VDP never reports the frame end.
        for _ in 0..1000 {
            if self.run_line() {
                break;
            }
        }
    }

    /// Emulates one scanline; returns true when it was the last of the frame.
    pub(crate) fn run_line(&mut self) -> bool {
        let ev = self.bus.begin_line();
        self.bus.set_z80_int(ev.z80_int);
        self.bus.update_light_gun();
        // Z80/PSG time is kept on the 68000's own timeline: whatever the previous
        // line overshot (already given to them) is carried here, exactly once.
        self.synced = self.synced.saturating_sub(LINE_MCLK);
        self.m68k_credit = self.m68k_credit.saturating_add(LINE_MCLK as i32);
        while self.m68k_credit > 0 {
            let cycles = self.m68k.step(&mut self.bus).max(1);
            self.bus.advance(cycles);
            let mut spent = cycles;
            let stall = self.bus.take_stall_cycles();
            if stall > 0 {
                self.bus.advance(stall);
                spent = spent.saturating_add(stall);
            }
            self.m68k_credit = self
                .m68k_credit
                .saturating_sub(spent.saturating_mul(M68K_DIV) as i32);
            let pos = self.timeline_pos();
            if pos.saturating_sub(self.synced) >= SLICE_MCLK {
                self.sync_to(pos);
            }
        }
        // The 68000 ended at or past the nominal end of the line: catch up to
        // where it really is, and let `run_line` carry the excess forward.
        self.sync_to(self.timeline_pos());
        self.drain_chips();
        ev.frame_done
    }

    /// 68000 position (MCLK) on the nominal line timeline used by Z80 and PSG.
    ///
    /// At the start of a line it equals the overshoot of the previous line,
    /// and it grows by every executed cycle, so the sum over lines is exact.
    fn timeline_pos(&self) -> u32 {
        (LINE_MCLK as i32).saturating_sub(self.m68k_credit).max(0) as u32
    }

    /// Catches the Z80 and the PSG up to line position `pos` (MCLK).
    fn sync_to(&mut self, pos: u32) {
        let delta = pos.saturating_sub(self.synced);
        self.synced = pos;
        if self.bus.take_z80_reset_request() {
            self.z80.reset();
            self.z80_credit = 0;
        }
        if self.bus.z80_running() {
            self.z80_credit = self.z80_credit.saturating_add(delta as i32);
            while self.z80_credit > 0 {
                let t = self.z80.step(&mut self.bus.z80_view()).max(1);
                self.z80_credit = self
                    .z80_credit
                    .saturating_sub(t.saturating_mul(Z80_DIV) as i32);
            }
        } else {
            self.z80_credit = 0;
        }
        self.psg_credit = self.psg_credit.saturating_add(delta);
        let ticks = self.psg_credit / Z80_DIV;
        self.psg_credit %= Z80_DIV;
        if ticks > 0 {
            self.bus.psg.clock(ticks);
        }
    }

    /// Moves the chips' pending samples into the mixer.
    fn drain_chips(&mut self) {
        let mut ym = std::mem::take(&mut self.scratch);
        ym.clear();
        self.bus.ym2612.drain(&mut ym);
        self.bus.mixer.push_ym(&ym);
        ym.clear();
        self.bus.psg.drain(&mut ym);
        self.bus.mixer.push_psg(&ym);
        self.scratch = ym;
    }
}
