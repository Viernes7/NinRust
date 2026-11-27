//! Loaded ROM image with its checksum.

use crate::crc32::crc32;
use crate::error::{CoreError, CoreResult};
use crate::system::SystemKind;

/// Maximum accepted ROM size in bytes (64 MiB).
pub const MAX_ROM_SIZE: usize = 64 * 1024 * 1024;

/// An immutable ROM image.
#[derive(Debug, Clone)]
pub struct RomImage {
    name: String,
    kind: SystemKind,
    data: Box<[u8]>,
    crc32: u32,
}

fn validate_len(len: usize) -> CoreResult<()> {
    if len == 0 {
        Err(CoreError::EmptyRom)
    } else if len > MAX_ROM_SIZE {
        Err(CoreError::RomTooLarge {
            max: MAX_ROM_SIZE,
            actual: len,
        })
    } else {
        Ok(())
    }
}

impl RomImage {
    /// Creates a ROM image, validating its size and computing its CRC-32.
    pub fn new(name: impl Into<String>, kind: SystemKind, data: Vec<u8>) -> CoreResult<Self> {
        validate_len(data.len())?;
        let crc32 = crc32(&data);
        Ok(Self {
            name: name.into(),
            kind,
            data: data.into_boxed_slice(),
            crc32,
        })
    }

    /// Display name of the ROM.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// System this ROM targets.
    pub fn kind(&self) -> SystemKind {
        self.kind
    }

    /// Raw ROM bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// CRC-32 of the ROM bytes.
    pub fn crc32(&self) -> u32 {
        self.crc32
    }

    /// Size in bytes.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the image has no bytes (never true for a constructed image).
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_rejected() {
        let r = RomImage::new("x", SystemKind::Nes, Vec::new());
        assert!(matches!(r, Err(CoreError::EmptyRom)));
    }

    #[test]
    fn size_validation() {
        assert!(validate_len(1).is_ok());
        assert!(validate_len(MAX_ROM_SIZE).is_ok());
        assert!(matches!(
            validate_len(MAX_ROM_SIZE + 1),
            Err(CoreError::RomTooLarge { .. })
        ));
    }

    #[test]
    fn crc_stored() {
        let r = RomImage::new("t", SystemKind::GameBoy, b"123456789".to_vec()).unwrap();
        assert_eq!(r.crc32(), 0xCBF4_3926);
        assert_eq!(r.len(), 9);
        assert!(!r.is_empty());
        assert_eq!(r.name(), "t");
        assert_eq!(r.kind(), SystemKind::GameBoy);
        assert_eq!(r.data(), b"123456789");
    }
}
