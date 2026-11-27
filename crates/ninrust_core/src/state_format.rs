//! Versioned little-endian save-state container and field codecs.

use crate::error::{CoreError, CoreResult};
use crate::system::SystemKind;

/// Magic bytes at the start of every save state.
pub const STATE_MAGIC: [u8; 4] = *b"NRST";
/// Size in bytes of the fixed header.
pub const STATE_HEADER_LEN: usize = 16;

/// Parsed save-state header.
///
/// Layout: magic(4) version(u16) kind(u8) reserved(u8 = 0) rom_crc32(u32)
/// payload_len(u32), all little-endian.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateHeader {
    /// Format version chosen by the core.
    pub version: u16,
    /// System that produced the state.
    pub kind: SystemKind,
    /// CRC-32 of the ROM the state belongs to.
    pub rom_crc32: u32,
    /// Payload length in bytes.
    pub payload_len: u32,
}

/// Builds a save-state container. A payload larger than `u32::MAX` bytes is
/// not supported; its length field saturates and decoding will reject it.
pub fn encode_state(
    header_version: u16,
    kind: SystemKind,
    rom_crc32: u32,
    payload: &[u8],
) -> Vec<u8> {
    let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(STATE_HEADER_LEN + payload.len());
    out.extend_from_slice(&STATE_MAGIC);
    out.extend_from_slice(&header_version.to_le_bytes());
    out.push(kind.to_u8());
    out.push(0);
    out.extend_from_slice(&rom_crc32.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn corrupted(msg: &str) -> CoreError {
    CoreError::StateCorrupted(msg.to_string())
}

/// Validates a container and returns its header and payload.
pub fn decode_state(
    bytes: &[u8],
    expected_kind: SystemKind,
    expected_crc32: u32,
) -> CoreResult<(StateHeader, &[u8])> {
    let mut r = StateReader::new(bytes);
    let magic = r
        .read_bytes(4)
        .map_err(|_| corrupted("Save state is too short."))?;
    if magic != STATE_MAGIC {
        return Err(corrupted("Invalid save state signature."));
    }
    let short = |_| corrupted("Save state header is truncated.");
    let version = r.read_u16().map_err(short)?;
    let kind_id = r.read_u8().map_err(short)?;
    let _reserved = r.read_u8().map_err(short)?;
    let rom_crc32 = r.read_u32().map_err(short)?;
    let payload_len = r.read_u32().map_err(short)?;
    let kind = SystemKind::from_u8(kind_id).ok_or_else(|| corrupted("Unknown system id."))?;
    if kind != expected_kind {
        return Err(CoreError::StateMismatch(
            "This save state belongs to a different system.".to_string(),
        ));
    }
    if rom_crc32 != expected_crc32 {
        return Err(CoreError::StateMismatch(
            "This save state belongs to a different game.".to_string(),
        ));
    }
    let payload_size =
        usize::try_from(payload_len).map_err(|_| corrupted("Bad payload length."))?;
    if r.remaining() != payload_size {
        return Err(corrupted("Payload length does not match the data."));
    }
    let payload = r.read_bytes(payload_size)?;
    let header = StateHeader {
        version,
        kind,
        rom_crc32,
        payload_len,
    };
    Ok((header, payload))
}

/// Appends little-endian values to a byte buffer.
#[derive(Debug, Default)]
pub struct StateWriter {
    buf: Vec<u8>,
}

impl StateWriter {
    /// Creates an empty writer.
    pub fn new() -> Self {
        Self::default()
    }
    /// Writes a `u8`.
    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    /// Writes a `u16`.
    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Writes a `u32`.
    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Writes a `u64`.
    pub fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Writes an `i16`.
    pub fn write_i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Writes an `i32`.
    pub fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Writes a `bool` as one byte.
    pub fn write_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }
    /// Writes raw bytes without a length prefix.
    pub fn write_bytes(&mut self, v: &[u8]) {
        self.buf.extend_from_slice(v);
    }
    /// Writes bytes with a `u32` length prefix (saturating at `u32::MAX`
    /// bytes, which is unreachable in practice).
    pub fn write_blob(&mut self, v: &[u8]) {
        let len = u32::try_from(v.len()).unwrap_or(u32::MAX);
        self.write_u32(len);
        self.buf
            .extend_from_slice(v.get(..len as usize).unwrap_or(v));
    }
    /// Consumes the writer and returns the bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// Reads little-endian values from a byte slice.
#[derive(Debug)]
pub struct StateReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> StateReader<'a> {
    /// Creates a reader over `data`.
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take<const N: usize>(&mut self) -> CoreResult<[u8; N]> {
        let s = self.read_bytes(N)?;
        let mut a = [0u8; N];
        a.copy_from_slice(s);
        Ok(a)
    }

    /// Reads a `u8`.
    pub fn read_u8(&mut self) -> CoreResult<u8> {
        Ok(self.take::<1>()?[0])
    }
    /// Reads a `u16`.
    pub fn read_u16(&mut self) -> CoreResult<u16> {
        Ok(u16::from_le_bytes(self.take()?))
    }
    /// Reads a `u32`.
    pub fn read_u32(&mut self) -> CoreResult<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    /// Reads a `u64`.
    pub fn read_u64(&mut self) -> CoreResult<u64> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    /// Reads an `i16`.
    pub fn read_i16(&mut self) -> CoreResult<i16> {
        Ok(i16::from_le_bytes(self.take()?))
    }
    /// Reads an `i32`.
    pub fn read_i32(&mut self) -> CoreResult<i32> {
        Ok(i32::from_le_bytes(self.take()?))
    }
    /// Reads a `bool` (any non-zero byte is true).
    pub fn read_bool(&mut self) -> CoreResult<bool> {
        Ok(self.read_u8()? != 0)
    }

    /// Reads `len` raw bytes.
    pub fn read_bytes(&mut self, len: usize) -> CoreResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| corrupted("Length overflow."))?;
        let s = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| corrupted("Unexpected end of save state data."))?;
        self.pos = end;
        Ok(s)
    }

    /// Reads a blob written by [`StateWriter::write_blob`].
    pub fn read_blob(&mut self) -> CoreResult<&'a [u8]> {
        let len = self.read_u32()?;
        let len = usize::try_from(len).map_err(|_| corrupted("Bad blob length."))?;
        self.read_bytes(len)
    }

    /// Fills `out` with the next `out.len()` bytes.
    pub fn read_into(&mut self, out: &mut [u8]) -> CoreResult<()> {
        let s = self.read_bytes(out.len())?;
        out.copy_from_slice(s);
        Ok(())
    }

    /// Number of unread bytes.
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// Whether all bytes have been consumed.
    pub fn is_finished(&self) -> bool {
        self.remaining() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: SystemKind = SystemKind::Nes;

    #[test]
    fn container_round_trip() {
        let bytes = encode_state(3, K, 0xDEAD_BEEF, b"hello");
        assert_eq!(bytes.len(), STATE_HEADER_LEN + 5);
        let (h, p) = decode_state(&bytes, K, 0xDEAD_BEEF).unwrap();
        assert_eq!(h.version, 3);
        assert_eq!(h.kind, K);
        assert_eq!(h.payload_len, 5);
        assert_eq!(p, b"hello");
    }

    #[test]
    fn decode_errors() {
        let good = encode_state(1, K, 7, b"abc");
        let mut bad = good.clone();
        bad[0] = b'X';
        assert!(matches!(
            decode_state(&bad, K, 7),
            Err(CoreError::StateCorrupted(_))
        ));
        assert!(matches!(
            decode_state(&good[..10], K, 7),
            Err(CoreError::StateCorrupted(_))
        ));
        assert!(matches!(
            decode_state(&[], K, 7),
            Err(CoreError::StateCorrupted(_))
        ));
        assert!(matches!(
            decode_state(&good, SystemKind::Snes, 7),
            Err(CoreError::StateMismatch(_))
        ));
        assert!(matches!(
            decode_state(&good, K, 8),
            Err(CoreError::StateMismatch(_))
        ));
        assert!(matches!(
            decode_state(&good[..good.len() - 1], K, 7),
            Err(CoreError::StateCorrupted(_))
        ));
        let mut extra = good.clone();
        extra.push(0);
        assert!(matches!(
            decode_state(&extra, K, 7),
            Err(CoreError::StateCorrupted(_))
        ));
    }

    #[test]
    fn writer_reader_round_trip() {
        let mut w = StateWriter::new();
        w.write_u8(1);
        w.write_u16(0x1234);
        w.write_u32(0xAABB_CCDD);
        w.write_u64(u64::MAX - 1);
        w.write_i16(-5);
        w.write_i32(-70000);
        w.write_bool(true);
        w.write_bytes(&[9, 8]);
        w.write_blob(&[1, 2, 3]);
        let bytes = w.into_bytes();
        let mut r = StateReader::new(&bytes);
        assert_eq!(r.read_u8().unwrap(), 1);
        assert_eq!(r.read_u16().unwrap(), 0x1234);
        assert_eq!(r.read_u32().unwrap(), 0xAABB_CCDD);
        assert_eq!(r.read_u64().unwrap(), u64::MAX - 1);
        assert_eq!(r.read_i16().unwrap(), -5);
        assert_eq!(r.read_i32().unwrap(), -70000);
        assert!(r.read_bool().unwrap());
        let mut two = [0u8; 2];
        r.read_into(&mut two).unwrap();
        assert_eq!(two, [9, 8]);
        assert_eq!(r.read_blob().unwrap(), &[1, 2, 3]);
        assert!(r.is_finished());
    }

    #[test]
    fn read_past_end() {
        let mut r = StateReader::new(&[1]);
        assert!(matches!(r.read_u16(), Err(CoreError::StateCorrupted(_))));
        assert!(matches!(
            r.read_bytes(usize::MAX),
            Err(CoreError::StateCorrupted(_))
        ));
        let mut b = StateReader::new(&[255, 255, 255, 255, 1]);
        assert!(matches!(b.read_blob(), Err(CoreError::StateCorrupted(_))));
    }
}
