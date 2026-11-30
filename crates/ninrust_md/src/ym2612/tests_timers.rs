use super::*;

fn reg(chip: &mut Ym2612, r: u8, v: u8) {
    chip.write(0, r);
    chip.write(1, v);
}

fn run_samples(chip: &mut Ym2612, n: u32) {
    chip.clock(n * CYCLES_PER_SAMPLE);
}

#[test]
fn timer_a_overflows_after_expected_samples() {
    let mut chip = Ym2612::new();
    reg(&mut chip, 0x24, 0xFF); // A = 0x3FC
    reg(&mut chip, 0x25, 0x00);
    reg(&mut chip, 0x27, 0x05); // load + enable A
    run_samples(&mut chip, 3);
    assert_eq!(chip.read_status() & 1, 0);
    run_samples(&mut chip, 1);
    assert_eq!(chip.read_status() & 1, 1);
    // Reset the flag; it sets again after another full period.
    reg(&mut chip, 0x27, 0x15 | 0x10);
    assert_eq!(chip.read_status() & 1, 0);
    run_samples(&mut chip, 4);
    assert_eq!(chip.read_status() & 1, 1);
}

#[test]
fn timer_a_without_enable_sets_no_flag() {
    let mut chip = Ym2612::new();
    reg(&mut chip, 0x24, 0xFF);
    reg(&mut chip, 0x27, 0x01);
    run_samples(&mut chip, 50);
    assert_eq!(chip.read_status() & 1, 0);
}

#[test]
fn timer_b_overflows_in_sixteen_sample_units() {
    let mut chip = Ym2612::new();
    reg(&mut chip, 0x26, 0xFE); // 2 units = 32 samples
    reg(&mut chip, 0x27, 0x0A); // load + enable B
    run_samples(&mut chip, 31);
    assert_eq!(chip.read_status() & 2, 0);
    run_samples(&mut chip, 1);
    assert_eq!(chip.read_status() & 2, 2);
    reg(&mut chip, 0x27, 0x2B); // reset B flag, keep running
    assert_eq!(chip.read_status() & 2, 0);
    run_samples(&mut chip, 32);
    assert_eq!(chip.read_status() & 2, 2);
}

#[test]
fn busy_flag_clears_with_time() {
    let mut chip = Ym2612::new();
    reg(&mut chip, 0x22, 0);
    assert_eq!(chip.read_status() & 0x80, 0x80);
    chip.clock(40);
    assert_eq!(chip.read_status() & 0x80, 0);
}

#[test]
fn csm_keys_channel_three_on_timer_a_overflow() {
    let mut chip = Ym2612::new();
    reg(&mut chip, 0x24, 0xFF);
    reg(&mut chip, 0x27, 0x85); // CSM mode, load A
    run_samples(&mut chip, 4);
    assert!(chip.channels[2].ops[0].key);
    run_samples(&mut chip, 1);
    assert!(!chip.channels[2].ops[0].key);
}
