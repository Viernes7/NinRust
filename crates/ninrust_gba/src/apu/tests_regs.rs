use super::*;

fn on() -> Apu {
    let mut a = Apu::new(48_000);
    a.write_io8(0x84, 0x80);
    a
}

#[test]
fn readback_masks() {
    let mut a = on();
    a.write_io16(0x60, 0xFFFF);
    assert_eq!(a.read_io16(0x60), 0x007F);
    a.write_io16(0x62, 0xFFFF);
    assert_eq!(a.read_io16(0x62), 0xFFC0);
    a.write_io16(0x64, 0xFFFF);
    assert_eq!(a.read_io16(0x64), 0x4000);
    a.write_io16(0x68, 0xFFFF);
    assert_eq!(a.read_io16(0x68), 0xFFC0);
    a.write_io16(0x6C, 0x7FFF);
    assert_eq!(a.read_io16(0x6C), 0x4000);
    a.write_io16(0x70, 0xFFFF);
    assert_eq!(a.read_io16(0x70), 0x00E0);
    a.write_io16(0x72, 0xFFFF);
    assert_eq!(a.read_io16(0x72), 0xE000);
    a.write_io16(0x78, 0xFFFF);
    assert_eq!(a.read_io16(0x78), 0xFF00);
    a.write_io16(0x7C, 0x7FFF);
    assert_eq!(a.read_io16(0x7C), 0x40FF);
    a.write_io16(0x80, 0xFFFF);
    assert_eq!(a.read_io16(0x80), 0xFF77);
    a.write_io16(0x82, 0xFFFF);
    assert_eq!(a.read_io16(0x82), 0x770F);
    a.write_io16(0x88, 0xFFFF);
    assert_eq!(a.read_io16(0x88), 0xC3FE);
    assert_eq!(Apu::new(48_000).read_io16(0x88), 0x0200);
    assert_eq!(a.read_io32_fifo_is_zero(), 0);
}

impl Apu {
    fn read_io32_fifo_is_zero(&self) -> u16 {
        self.read_io16(0xA0) | self.read_io16(0xA4)
    }
}

#[test]
fn master_off_resets_and_locks_psg() {
    let mut a = on();
    a.write_io8(0x80, 0x77);
    a.write_io8(0x69, 0xF0);
    a.write_io8(0x6D, 0x80);
    assert_eq!(a.read_io8(0x84), 0x82);
    a.write_io8(0x84, 0);
    assert_eq!(a.read_io8(0x84), 0);
    assert_eq!(a.read_io8(0x80), 0);
    assert_eq!(a.read_io8(0x69), 0);
    a.write_io8(0x80, 0x77);
    a.write_io8(0x69, 0xF0);
    assert_eq!(a.read_io8(0x80), 0);
    assert_eq!(a.read_io8(0x69), 0);
    // SOUNDCNT_H and bias stay writable.
    a.write_io8(0x82, 0x03);
    assert_eq!(a.read_io8(0x82), 3);
    a.write_io8(0x84, 0x80);
    a.write_io8(0x80, 0x77);
    assert_eq!(a.read_io8(0x80), 0x77);
}

#[test]
fn wave_ram_bank_swapping() {
    let mut a = on();
    // Playback bank 0 selected: the CPU accesses bank 1.
    a.write_io8(0x70, 0x00);
    a.write_io8(0x90, 0xAB);
    assert_eq!(a.ch3.ram[1][0], 0xAB);
    assert_eq!(a.ch3.ram[0][0], 0);
    assert_eq!(a.read_io8(0x90), 0xAB);
    // Select bank 1 for playback: the CPU now sees bank 0.
    a.write_io8(0x70, 0x40);
    assert_eq!(a.read_io8(0x90), 0);
    a.write_io8(0x91, 0xCD);
    assert_eq!(a.ch3.ram[0][1], 0xCD);
    // Wave RAM survives the master switch and is writable while off.
    a.write_io8(0x84, 0);
    a.write_io8(0x92, 0x11);
    assert_eq!(a.read_io8(0x92), 0x11);
    assert_eq!(a.ch3.ram[1][0], 0xAB);
}

#[test]
fn wave_output_follows_ram_and_volume() {
    let mut a = on();
    a.write_io8(0x70, 0x40); // CPU -> bank 0... playing bank 1 (zeros)
    a.write_io8(0x90, 0xF1);
    a.write_io8(0x70, 0x80); // playback bank 0, DAC on
    a.write_io8(0x73, 0x20); // 100%
    a.write_io8(0x74, 0xFF);
    a.write_io8(0x75, 0x87);
    assert_eq!(a.ch3.output(), 15);
    a.step(8);
    assert_eq!(a.ch3.output(), 1);
}
