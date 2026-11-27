//! PAL (2A07) APU tables, frame counter timing and clock.

use super::Apu;
use super::dmc::Dmc;
use super::frame_counter::{FrameCounter, TIMING_NTSC, TIMING_PAL};
use super::noise::Noise;
use super::tables::{DMC_RATES, DMC_RATES_PAL, NOISE_PERIODS, NOISE_PERIODS_PAL};
use super::tables::{dmc_rates, noise_periods};
use super::tests::tick_n;
use crate::region::Region;
use ninrust_core::state_format::{StateReader, StateWriter};

/// CPU cycles between two LFSR shifts of `noise` (after the first immediate one).
fn shift_interval(noise: &mut Noise) -> u32 {
    noise.clock_timer();
    let before = noise.lfsr();
    let mut n = 1;
    loop {
        noise.clock_timer();
        if noise.lfsr() != before {
            return n;
        }
        n += 1;
        assert!(n < 10_000);
    }
}

#[test]
fn tables_match_the_nesdev_wiki() {
    assert_eq!(
        NOISE_PERIODS_PAL,
        [
            4, 8, 14, 30, 60, 88, 118, 148, 188, 236, 354, 472, 708, 944, 1890, 3778
        ]
    );
    assert_eq!(
        DMC_RATES_PAL,
        [
            398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50
        ]
    );
    assert_eq!(noise_periods(Region::Ntsc), &NOISE_PERIODS);
    assert_eq!(dmc_rates(Region::Ntsc), &DMC_RATES);
    assert_eq!(noise_periods(Region::Pal), &NOISE_PERIODS_PAL);
    assert_eq!(dmc_rates(Region::Pal), &DMC_RATES_PAL);
}

#[test]
fn noise_uses_the_region_period_table() {
    for (region, table) in [
        (Region::Ntsc, NOISE_PERIODS),
        (Region::Pal, NOISE_PERIODS_PAL),
    ] {
        for index in [2u8, 9, 15] {
            let mut noise = Noise::with_region(region);
            noise.write_register(2, index);
            assert_eq!(
                shift_interval(&mut noise),
                u32::from(table[usize::from(index)]),
                "{region} index {index}"
            );
        }
    }
}

#[test]
fn noise_state_keeps_its_rate_index_across_regions() {
    let mut ntsc = Noise::new();
    ntsc.write_register(2, 0x0F);
    let mut w = StateWriter::new();
    ntsc.save(&mut w);
    let bytes = w.into_bytes();
    let mut pal = Noise::with_region(Region::Pal);
    pal.load_state(&mut StateReader::new(&bytes)).unwrap();
    // The saved timer was 0: the first clock shifts at once, then the PAL period applies.
    assert_eq!(shift_interval(&mut pal), 3778);
}

#[test]
fn dmc_uses_the_region_rate_table() {
    // A level change happens each time `bits_remaining` ticks: with a loaded
    // shift register the output moves every `rate` cycles.
    for (region, table) in [(Region::Ntsc, DMC_RATES), (Region::Pal, DMC_RATES_PAL)] {
        let mut dmc = Dmc::with_region(region);
        dmc.write_register(0, 0x0F);
        dmc.write_register(1, 0x40);
        dmc.write_register(3, 0x00);
        dmc.set_enabled(true);
        dmc.dma_complete(0xFF);
        let rate = u32::from(table[15]);
        // Run until the first byte is loaded into the shift register, then see the
        // level start rising on a rate boundary.
        let mut last = dmc.output();
        let mut changes = Vec::new();
        for t in 0..(rate * 40) {
            dmc.clock_timer();
            if dmc.output() != last {
                changes.push(t);
                last = dmc.output();
            }
        }
        assert!(changes.len() >= 2, "{region}: {changes:?}");
        assert_eq!(changes[1] - changes[0], rate, "{region}");
    }
}

fn events(region: Region, five_step: bool, ticks: u32) -> (Vec<u32>, Vec<u32>) {
    let mut fc = FrameCounter::with_region(region);
    let (mut quarters, mut halves) = (Vec::new(), Vec::new());
    // `i` below is the cycle index inside the sequence (the reset tick is cycle 0).
    let first = u32::from(five_step);
    if five_step {
        fc.write(0x80, false);
        // 3 ticks until the reset tick (cycle 0 of the new sequence).
        fc.tick();
        fc.tick();
        let ev = fc.tick();
        assert!(ev.quarter && ev.half, "$4017 bit 7 clocks both units");
    }
    for i in 0..ticks {
        let ev = fc.tick();
        if ev.quarter {
            quarters.push(i + first);
        }
        if ev.half {
            halves.push(i + first);
        }
    }
    (quarters, halves)
}

#[test]
fn pal_four_step_sequence_positions() {
    let (q, h) = events(Region::Pal, false, 33_254 * 2);
    assert_eq!(&q[..4], &[8313, 16627, 24939, 33253]);
    assert_eq!(&h[..2], &[16627, 33253]);
    // The sequence repeats every 33254 cycles.
    assert_eq!(q[4], 33_254 + 8313);
    assert_eq!(TIMING_PAL.period_4, 33_254);
}

#[test]
fn pal_five_step_sequence_positions() {
    let (q, h) = events(Region::Pal, true, 41_566 + 100);
    assert_eq!(&q[..4], &[8313, 16627, 24939, 41565]);
    assert_eq!(&h[..2], &[16627, 41565]);
    assert_eq!(TIMING_PAL.period_5, 41_566);
}

#[test]
fn ntsc_frame_counter_is_unchanged() {
    let (q, h) = events(Region::Ntsc, false, 29_830);
    assert_eq!(q, [7457, 14913, 22371, 29829]);
    assert_eq!(h, [14913, 29829]);
    assert_eq!(
        (TIMING_NTSC.period_4, TIMING_NTSC.period_5),
        (29_830, 37_282)
    );
}

#[test]
fn pal_frame_irq_timing() {
    let mut apu = Apu::with_region(48_000, Region::Pal);
    tick_n(&mut apu, 33_252);
    assert!(!apu.irq_line());
    apu.tick();
    assert!(apu.irq_line(), "flag set at PAL cycle 33252 (index)");
    apu.read_status();
    apu.tick();
    assert!(apu.irq_line(), "second consecutive cycle");
    apu.read_status();
    apu.tick();
    assert!(apu.irq_line(), "first cycle of the next sequence");
    apu.read_status();
    apu.tick();
    assert!(!apu.irq_line());
}

#[test]
fn pal_apu_resamples_with_the_pal_clock() {
    let mut apu = Apu::with_region(48_000, Region::Pal);
    tick_n(&mut apu, 1_662_607);
    let mut out = Vec::new();
    apu.drain_samples(&mut out);
    let frames = out.len() / 2;
    assert!(
        frames.abs_diff(48_000) <= 2,
        "{frames} sample frames in one PAL second"
    );
    assert_eq!(apu.region(), Region::Pal);
}

#[test]
fn ntsc_apu_resamples_with_the_ntsc_clock() {
    let mut apu = Apu::new(48_000);
    tick_n(&mut apu, 1_789_773);
    let mut out = Vec::new();
    apu.drain_samples(&mut out);
    assert!((out.len() / 2).abs_diff(48_000) <= 2);
}

#[test]
fn frame_counter_state_from_the_other_region_is_clamped() {
    let mut pal = FrameCounter::with_region(Region::Pal);
    for _ in 0..32_000 {
        pal.tick();
    }
    let mut w = StateWriter::new();
    pal.save(&mut w);
    let bytes = w.into_bytes();
    let mut ntsc = FrameCounter::new();
    ntsc.load_state(&mut StateReader::new(&bytes)).unwrap();
    for _ in 0..40_000 {
        ntsc.tick();
    }
}
