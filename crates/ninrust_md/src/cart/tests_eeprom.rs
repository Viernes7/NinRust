//! I2C protocol tests for the serial EEPROM, driven by a bit-banging master.

use super::eeprom::Eeprom;
use super::eeprom_db::{Chip, SEGA};
use ninrust_core::state_format::{StateReader, StateWriter};

/// Bit-banging I2C master on top of [`Eeprom::update`].
struct Master {
    e: Eeprom,
}

impl Master {
    fn new(chip: Chip) -> Self {
        Self {
            e: Eeprom::new(chip, SEGA),
        }
    }

    fn start(&mut self) {
        self.e.update(true, false);
        self.e.update(true, true);
        self.e.update(false, true);
        self.e.update(false, false);
    }

    fn stop(&mut self) {
        self.e.update(false, false);
        self.e.update(false, true);
        self.e.update(true, true);
    }

    /// Clocks one bit and returns the SDA level seen while SCL is high.
    fn bit(&mut self, b: bool) -> bool {
        self.e.update(b, false);
        self.e.update(b, true);
        let seen = self.e.line();
        self.e.update(b, false);
        seen
    }

    /// Sends a byte and returns whether the chip acknowledged it.
    fn send(&mut self, byte: u8) -> bool {
        for i in (0..8).rev() {
            self.bit(byte >> i & 1 != 0);
        }
        !self.bit(true)
    }

    /// Reads a byte, then sends ACK (`true`) or NACK.
    fn recv(&mut self, ack: bool) -> u8 {
        let mut v = 0;
        for _ in 0..8 {
            v = v << 1 | u8::from(self.bit(true));
        }
        self.bit(!ack);
        v
    }
}

fn write_mode1(m: &mut Master, addr: u8, bytes: &[u8]) {
    m.start();
    assert!(m.send(addr << 1));
    for &b in bytes {
        assert!(m.send(b));
    }
    m.stop();
}

fn read_mode1(m: &mut Master, addr: u8, n: usize) -> Vec<u8> {
    m.start();
    assert!(m.send(addr << 1 | 1));
    let out = (0..n).map(|i| m.recv(i + 1 < n)).collect();
    m.stop();
    out
}

#[test]
fn cells_start_erased_and_standby_ignores_clocks() {
    let mut m = Master::new(Chip::X24C01);
    assert!(m.e.data().iter().all(|&b| b == 0xFF));
    assert_eq!(m.e.data().len(), 128);
    m.start();
    assert!(m.send(0x00));
    m.stop();
    // After STOP the chip is back in standby and does not acknowledge.
    for i in (0..8).rev() {
        m.bit(0x80u8 >> i & 1 != 0);
    }
    assert!(m.bit(true), "no ACK in standby");
}

#[test]
fn mode1_write_then_read_back() {
    let mut m = Master::new(Chip::X24C01);
    write_mode1(&mut m, 0x15, &[0xA5]);
    assert_eq!(m.e.data()[0x15], 0xA5);
    assert!(m.e.take_dirty());
    assert!(!m.e.take_dirty());
    assert_eq!(read_mode1(&mut m, 0x15, 1), vec![0xA5]);
    // Current-address read continues from the next cell.
    assert_eq!(read_mode1(&mut m, 0x14, 3), vec![0xFF, 0xA5, 0xFF]);
}

#[test]
fn mode1_page_write_wraps_inside_four_bytes() {
    let mut m = Master::new(Chip::X24C01);
    write_mode1(&mut m, 0x02, &[1, 2, 3, 4, 5]);
    // Cells 2, 3, 0, 1 take bytes 1-4; the fifth wraps back onto cell 2.
    assert_eq!(&m.e.data()[0..4], &[3, 4, 5, 2]);
    assert_eq!(m.e.data()[4], 0xFF);
}

#[test]
fn sequential_read_wraps_at_end_of_array() {
    let mut m = Master::new(Chip::X24C01);
    write_mode1(&mut m, 0x7F, &[0x11]);
    write_mode1(&mut m, 0x00, &[0x22]);
    assert_eq!(read_mode1(&mut m, 0x7F, 2), vec![0x11, 0x22]);
}

#[test]
fn mode2_device_and_word_address() {
    let mut m = Master::new(Chip::C24C02);
    m.start();
    assert!(m.send(0xA0));
    assert!(m.send(0x20));
    assert!(m.send(0x5A));
    m.stop();
    assert_eq!(m.e.data()[0x20], 0x5A);
    // Random read: dummy write sets the address, repeated START reads.
    m.start();
    assert!(m.send(0xA0));
    assert!(m.send(0x20));
    m.start();
    assert!(m.send(0xA1));
    assert_eq!(m.recv(false), 0x5A);
    m.stop();
    // Wrong device type is not acknowledged.
    m.start();
    assert!(!m.send(0xB0));
    m.stop();
}

#[test]
fn mode2_block_bits_extend_the_address() {
    let mut m = Master::new(Chip::C24C08);
    m.start();
    assert!(m.send(0xA0 | 2 << 1));
    assert!(m.send(0x05));
    assert!(m.send(0x77));
    m.stop();
    assert_eq!(m.e.data()[0x205], 0x77);
    m.start();
    assert!(m.send(0xA0 | 2 << 1));
    assert!(m.send(0x05));
    m.start();
    assert!(m.send(0xA0 | 2 << 1 | 1));
    assert_eq!(m.recv(false), 0x77);
    m.stop();
}

#[test]
fn mode2_page_size_follows_the_chip() {
    let mut m = Master::new(Chip::C24C02);
    m.start();
    assert!(m.send(0xA0));
    assert!(m.send(0x06));
    for b in [1, 2, 3] {
        assert!(m.send(b));
    }
    m.stop();
    // 8-byte page: 6, 7 then wraps to 0.
    assert_eq!((m.e.data()[6], m.e.data()[7], m.e.data()[0]), (1, 2, 3));
    let mut m = Master::new(Chip::C24C16);
    m.start();
    assert!(m.send(0xA0));
    assert!(m.send(0x0E));
    for b in [1, 2, 3] {
        assert!(m.send(b));
    }
    m.stop();
    // 16-byte page: 0x0E, 0x0F then back to 0x00.
    assert_eq!((m.e.data()[0xE], m.e.data()[0xF], m.e.data()[0]), (1, 2, 3));
}

#[test]
fn master_nack_ends_the_read() {
    let mut m = Master::new(Chip::X24C01);
    write_mode1(&mut m, 0x00, &[0xAB]);
    m.start();
    assert!(m.send(0x01));
    assert_eq!(m.recv(false), 0xAB);
    // After a NACK the chip stops driving until the next START.
    assert!(m.bit(true));
    m.stop();
}

#[test]
fn pin_bits_and_wired_and_readback() {
    let mut e = Eeprom::new(Chip::X24C01, SEGA);
    assert!(e.claims_write(0x20_0001) && e.claims_read(0x20_0001));
    assert!(!e.claims_write(0x20_0000) && !e.claims_read(0x20_0002));
    assert!(!e.claims_read(0x1F_FFFF) && !e.claims_read(0x40_0001));
    assert_eq!(e.read_byte(), 1);
    e.write_byte(0b10); // SDA = 0, SCL = 1
    assert_eq!(e.read_byte(), 0);
    e.write_byte(0b11);
    assert_eq!(e.read_byte(), 1);
}

#[test]
fn state_round_trip_mid_transaction() {
    let mut m = Master::new(Chip::C24C02);
    m.start();
    assert!(m.send(0xA0));
    assert!(m.send(0x10));
    let mut w = StateWriter::new();
    m.e.save_state(&mut w);
    let bytes = w.into_bytes();
    let mut m2 = Master::new(Chip::C24C02);
    m2.e.load_state(&mut StateReader::new(&bytes)).unwrap();
    assert!(m2.send(0x99));
    m2.stop();
    assert_eq!(m2.e.data()[0x10], 0x99);
    // A different chip size is refused.
    let mut other = Eeprom::new(Chip::X24C01, SEGA);
    assert!(other.load_state(&mut StateReader::new(&bytes)).is_err());
}
