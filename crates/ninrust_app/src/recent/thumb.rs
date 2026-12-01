//! Small last-frame thumbnails stored next to the recent games list.
//!
//! File format: version byte `1`, width `u16` LE, height `u16` LE, RGBA bytes.

use std::path::PathBuf;

use ninrust_core::FrameBuffer;

use crate::error::AppResult;
use crate::storage::atomic::{read_optional, write_atomic};
use crate::storage::paths::AppPaths;

/// Maximum thumbnail width in pixels.
pub const MAX_THUMB_WIDTH: u32 = 128;
const VERSION: u8 = 1;
const HEADER: usize = 5;
const MAX_FILE_BYTES: usize = 1024 * 1024;

/// A decoded thumbnail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbImage {
    /// Width in pixels.
    pub w: u32,
    /// Height in pixels.
    pub h: u32,
    /// RGBA bytes, `w * h * 4` long.
    pub rgba: Vec<u8>,
}

/// Path of the thumbnail for a ROM CRC32.
pub fn thumb_path(paths: &AppPaths, crc32: u32) -> PathBuf {
    paths.thumbs_dir().join(format!("{crc32:08x}.thumb"))
}

fn downscale(frame: &FrameBuffer) -> Option<ThumbImage> {
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    if w == 0 || h == 0 || frame.pixels().len() < w * h * 4 {
        return None;
    }
    let step = w.div_ceil(MAX_THUMB_WIDTH as usize);
    let (tw, th) = (w / step, h / step);
    if tw == 0 || th == 0 {
        return None;
    }
    let src = frame.pixels();
    let mut rgba = Vec::with_capacity(tw * th * 4);
    for ty in 0..th {
        for tx in 0..tw {
            for c in 0..4 {
                let mut sum = 0usize;
                for dy in 0..step {
                    for dx in 0..step {
                        let i = ((ty * step + dy) * w + tx * step + dx) * 4 + c;
                        sum += usize::from(src.get(i).copied().unwrap_or(0));
                    }
                }
                rgba.push((sum / (step * step)) as u8);
            }
        }
    }
    Some(ThumbImage {
        w: tw as u32,
        h: th as u32,
        rgba,
    })
}

/// Downscales the frame to at most 128 px wide and stores it atomically.
pub fn save_thumb(paths: &AppPaths, crc32: u32, frame: &FrameBuffer) -> AppResult<()> {
    let Some(img) = downscale(frame) else {
        return Ok(());
    };
    let mut data = Vec::with_capacity(HEADER + img.rgba.len());
    data.push(VERSION);
    data.extend_from_slice(&(img.w as u16).to_le_bytes());
    data.extend_from_slice(&(img.h as u16).to_le_bytes());
    data.extend_from_slice(&img.rgba);
    write_atomic(&thumb_path(paths, crc32), &data)
}

/// Loads a thumbnail; missing, truncated, oversized or invalid files give `None`.
pub fn load_thumb(paths: &AppPaths, crc32: u32) -> Option<ThumbImage> {
    let path = thumb_path(paths, crc32);
    if std::fs::metadata(&path).ok()?.len() > MAX_FILE_BYTES as u64 {
        return None;
    }
    let data = read_optional(&path).ok()??;
    if data.len() < HEADER || data.len() > MAX_FILE_BYTES || *data.first()? != VERSION {
        return None;
    }
    let w = u32::from(u16::from_le_bytes([*data.get(1)?, *data.get(2)?]));
    let h = u32::from(u16::from_le_bytes([*data.get(3)?, *data.get(4)?]));
    let expected = (w as usize) * (h as usize) * 4;
    if w == 0 || h == 0 || data.len() != HEADER + expected {
        return None;
    }
    Some(ThumbImage {
        w,
        h,
        rgba: data.get(HEADER..)?.to_vec(),
    })
}
