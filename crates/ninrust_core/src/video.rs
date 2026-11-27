//! RGBA8 frame buffer.

use crate::crc32::crc32;

/// A row-major RGBA8 image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBuffer {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl FrameBuffer {
    /// Creates an opaque black frame buffer.
    pub fn new(width: u32, height: u32) -> Self {
        let count = (width as usize).saturating_mul(height as usize);
        let mut pixels = Vec::with_capacity(count.saturating_mul(4));
        for _ in 0..count {
            pixels.extend_from_slice(&[0, 0, 0, 255]);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Raw RGBA bytes.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Mutable raw RGBA bytes.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    fn offset(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?
            .checked_mul(4)?;
        Some(idx)
    }

    /// Sets a pixel; out-of-range coordinates are ignored.
    pub fn set_pixel(&mut self, x: u32, y: u32, rgba: [u8; 4]) {
        if let Some(slot) = self
            .offset(x, y)
            .and_then(|o| self.pixels.get_mut(o..o + 4))
        {
            slot.copy_from_slice(&rgba);
        }
    }

    /// Reads a pixel, or `None` when out of range.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let o = self.offset(x, y)?;
        let s = self.pixels.get(o..o + 4)?;
        Some([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?])
    }

    /// Fills the whole buffer with one color.
    pub fn fill(&mut self, rgba: [u8; 4]) {
        for chunk in self.pixels.chunks_exact_mut(4) {
            chunk.copy_from_slice(&rgba);
        }
    }

    /// CRC-32 of the pixel bytes.
    pub fn crc32(&self) -> u32 {
        crc32(&self.pixels)
    }

    /// Encodes the frame as a binary PPM (P6, RGB only).
    pub fn to_ppm(&self) -> Vec<u8> {
        let mut out = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        out.reserve(self.pixels.len() / 4 * 3);
        for px in self.pixels.chunks_exact(4) {
            out.extend_from_slice(px.get(..3).unwrap_or(&[0, 0, 0]));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_opaque_black() {
        let f = FrameBuffer::new(160, 144);
        assert_eq!(f.pixels().len(), 160 * 144 * 4);
        assert_eq!(f.pixel(0, 0), Some([0, 0, 0, 255]));
        assert_eq!(f.pixel(159, 143), Some([0, 0, 0, 255]));
    }

    #[test]
    fn out_of_range_is_safe() {
        let mut f = FrameBuffer::new(4, 4);
        f.set_pixel(4, 0, [1, 2, 3, 4]);
        f.set_pixel(0, 99, [1, 2, 3, 4]);
        f.set_pixel(u32::MAX, u32::MAX, [1, 2, 3, 4]);
        assert_eq!(f.pixel(4, 0), None);
        assert_eq!(f, FrameBuffer::new(4, 4));
    }

    #[test]
    fn crc_changes_and_fill() {
        let mut f = FrameBuffer::new(8, 8);
        let a = f.crc32();
        f.set_pixel(3, 3, [255, 0, 0, 255]);
        assert_eq!(f.pixel(3, 3), Some([255, 0, 0, 255]));
        assert_ne!(a, f.crc32());
        f.fill([9, 9, 9, 255]);
        assert_eq!(f.pixel(7, 7), Some([9, 9, 9, 255]));
        f.pixels_mut()[0] = 1;
        assert_eq!(f.pixel(0, 0), Some([1, 9, 9, 255]));
    }

    #[test]
    fn ppm_format() {
        let f = FrameBuffer::new(160, 144);
        let p = f.to_ppm();
        let header = b"P6\n160 144\n255\n";
        assert!(p.starts_with(header));
        assert_eq!(p.len(), header.len() + 160 * 144 * 3);
    }
}
