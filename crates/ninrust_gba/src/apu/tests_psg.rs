use super::*;

fn on() -> Apu {
    let mut a = Apu::new(48_000);
    a.write_io8(0x84, 0x80);
    a
}

#[test]
fn square_duty_timing() {
    let mut a = on();
    a.write_io8(0x69, 0xF0); // volume 15, constant
    a.write_io8(0x68, 0x00); // duty 12.5%
    a.write_io8(0x6C, 0xFF);
    a.write_io8(0x6D, 0x87); // freq 2047, trigger: 16 cycles per step
    for _ in 0..7 {
        assert_eq!(a.ch2.output(), 0);
        a.step(16);
    }
    assert_eq!(a.ch2.output(), 15);
    a.step(15);
    assert_eq!(a.ch2.output(), 15);
    a.step(1);
    assert_eq!(a.ch2.output(), 0);
}

#[test]
fn envelope_decreases_every_period() {
    let mut a = on();
    a.write_io8(0x69, 0xF1); // initial 15, decrease, period 1
    a.write_io8(0x6D, 0x80);
    a.write_io8(0x6C, 0x00);
    a.write_io8(0x68, 0x80); // 50% duty, step 0 high
    assert_eq!(a.ch2.output(), 15);
    a.step(8 * 32_768);
    assert_eq!(a.ch2.output(), 14);
    a.step(8 * 32_768);
    assert_eq!(a.ch2.output(), 13);
    // Increasing envelope saturates at 15.
    a.write_io8(0x69, 0x19);
    a.write_io8(0x6D, 0x80);
    a.step(8 * 32_768 * 16);
    assert_eq!(a.ch2.output(), 15);
}

#[test]
fn length_expiry_clears_flag() {
    let mut a = on();
    a.write_io8(0x68, 0x3F); // length counter = 1
    a.write_io8(0x69, 0xF0);
    a.write_io8(0x6D, 0xC0); // trigger + length enable
    assert_eq!(a.read_io8(0x84) & 2, 2);
    a.step(32_768);
    assert_eq!(a.read_io8(0x84) & 2, 0);
    assert_eq!(a.ch2.output(), 0);
    // Without length enable the channel keeps playing.
    a.write_io8(0x6D, 0x80);
    a.step(10 * 32_768);
    assert_eq!(a.read_io8(0x84) & 2, 2);
}

#[test]
fn dac_off_disables_channel() {
    let mut a = on();
    a.write_io8(0x69, 0xF0);
    a.write_io8(0x6D, 0x80);
    a.write_io8(0x69, 0x00);
    assert_eq!(a.read_io8(0x84) & 2, 0);
    a.write_io8(0x6D, 0x80);
    assert_eq!(a.read_io8(0x84) & 2, 0);
}

#[test]
fn sweep_overflow_disables_channel1() {
    let mut a = on();
    a.write_io8(0x60, 0x11); // period 1, add, shift 1
    a.write_io8(0x63, 0xF0);
    a.write_io8(0x64, 0xE8);
    a.write_io8(0x65, 0x83); // freq 1000
    assert_eq!(a.read_io8(0x84) & 1, 1);
    a.step(2 * 32_768);
    assert_eq!(a.read_io8(0x84) & 1, 1);
    a.step(32_768); // sweep clock at step 2: 1500, next would be 2250
    assert_eq!(a.read_io8(0x84) & 1, 0);
    // Overflow at trigger time.
    a.write_io8(0x64, 0xD0);
    a.write_io8(0x65, 0x87); // freq 2000
    assert_eq!(a.read_io8(0x84) & 1, 0);
}

fn lfsr_period(ctrl: u8) -> u32 {
    let mut n = noise::Noise::new();
    n.write(2, ctrl);
    for _ in 0..32 {
        n.clock_lfsr(); // flush the bits above the 7-bit window
    }
    let start = n.lfsr;
    let mut count = 0u32;
    loop {
        n.clock_lfsr();
        count += 1;
        if n.lfsr == start {
            return count;
        }
    }
}

#[test]
fn noise_lfsr_periods() {
    assert_eq!(lfsr_period(0x08), 127);
    assert_eq!(lfsr_period(0x00), 32_767);
}

#[test]
fn noise_timer_period_scales_with_clock() {
    let mut a = on();
    a.write_io8(0x79, 0xF0);
    a.write_io8(0x7C, 0x00); // divider 0, shift 0: 8 * 4 = 32 cycles per shift
    a.write_io8(0x7D, 0x80);
    assert_eq!(a.ch4.lfsr, 0x7FFF);
    a.step(31);
    assert_eq!(a.ch4.lfsr, 0x7FFF);
    a.step(1);
    assert_ne!(a.ch4.lfsr, 0x7FFF);
}
