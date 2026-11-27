//! SNES cartridge header parser (no magic: candidates are scored).

/// ROM mapping layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnesLayout {
    /// LoROM (header at 0x7FC0).
    LoRom,
    /// HiROM (header at 0xFFC0).
    HiRom,
    /// ExHiROM (header at 0x40FFC0).
    ExHiRom,
}

impl SnesLayout {
    fn name(self) -> &'static str {
        match self {
            SnesLayout::LoRom => "LoROM",
            SnesLayout::HiRom => "HiROM",
            SnesLayout::ExHiRom => "ExHiROM",
        }
    }
}

/// Parsed SNES header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnesHeader {
    /// Game title.
    pub title: String,
    /// Mapping layout.
    pub layout: SnesLayout,
    /// FastROM flag.
    pub fast_rom: bool,
    /// Coprocessor name, if any.
    pub coprocessor: Option<String>,
    /// ROM size in bytes from the size code.
    pub rom_size: usize,
    /// SRAM size in bytes from the size code.
    pub ram_size: usize,
    /// Region byte.
    pub region: u8,
    /// Whether the file has a 512-byte copier header.
    pub copier_header: bool,
}

const CANDIDATES: [(SnesLayout, usize); 3] = [
    (SnesLayout::LoRom, 0x7FC0),
    (SnesLayout::HiRom, 0xFFC0),
    (SnesLayout::ExHiRom, 0x40FFC0),
];

fn score(h: &[u8], layout: SnesLayout) -> u32 {
    let mut s = 0;
    let rd16 = |o: usize| -> Option<u16> { Some(u16::from_le_bytes([*h.get(o)?, *h.get(o + 1)?])) };
    if let (Some(c), Some(k)) = (rd16(0x1E), rd16(0x1C))
        && c.wrapping_add(k) == 0xFFFF
    {
        s += 2;
    }
    if let Some(&mode) = h.get(0x15) {
        let low = mode & 0x0F;
        let ok = match layout {
            SnesLayout::LoRom => low == 0 || low == 2,
            SnesLayout::HiRom => low == 1,
            SnesLayout::ExHiRom => low == 5,
        };
        if ok {
            s += 1;
        }
    }
    if rd16(0x3C).is_some_and(|v| v >= 0x8000) {
        s += 1;
    }
    if h.get(0..0x15)
        .is_some_and(|t| t.iter().all(|b| (0x20..=0x7E).contains(b)))
    {
        s += 1;
    }
    s
}

fn coprocessor(chip: u8) -> Option<String> {
    let s = match chip {
        0x00..=0x02 => return None,
        0x03..=0x05 => "DSP",
        0x13..=0x15 | 0x1A => "SuperFX",
        0x25 => "OBC1",
        0x32 | 0x34 | 0x35 => "SA-1",
        0x43 | 0x45 => "S-DD1",
        0x55 => "S-RTC",
        0xE3 => "Super Game Boy",
        0xF3 => "CX4",
        0xF5 | 0xF9 => "SPC7110",
        0xF6 => "ST010/ST011/ST018",
        other => return Some(format!("Unknown (0x{other:02X})")),
    };
    Some(s.to_string())
}

fn kib(code: u8) -> usize {
    if code == 0 || code > 16 {
        0
    } else {
        1024usize << code
    }
}

/// Parses a SNES header, or returns `None` when no candidate scores >= 2.
pub fn parse(data: &[u8]) -> Option<SnesHeader> {
    let copier_header = data.len() % 1024 == 512;
    let body = if copier_header {
        data.get(512..)?
    } else {
        data
    };
    let mut best: Option<(u32, SnesLayout, &[u8])> = None;
    for (layout, off) in CANDIDATES {
        let Some(h) = body.get(off..off + 0x40) else {
            continue;
        };
        let sc = score(h, layout);
        if best.is_none_or(|(b, _, _)| sc > b) {
            best = Some((sc, layout, h));
        }
    }
    let (sc, layout, h) = best?;
    if sc < 2 {
        return None;
    }
    let mode = *h.get(0x15)?;
    Some(SnesHeader {
        title: h.get(0..0x15).map(super::header_gb::ascii_text)?,
        layout,
        fast_rom: mode & 0x10 != 0,
        coprocessor: coprocessor(*h.get(0x16)?),
        rom_size: kib(*h.get(0x17)?),
        ram_size: kib(*h.get(0x18)?),
        region: *h.get(0x19)?,
        copier_header,
    })
}

impl SnesHeader {
    /// One-line description.
    pub fn summary(&self) -> String {
        let mut s = self.layout.name().to_string();
        if self.fast_rom {
            s.push_str(", FastROM");
        }
        if let Some(c) = &self.coprocessor {
            s.push_str(", ");
            s.push_str(c);
        }
        s.push_str(&format!(", ROM {} KiB", self.rom_size / 1024));
        if self.ram_size > 0 {
            s.push_str(&format!(", SRAM {} KiB", self.ram_size / 1024));
        }
        if self.copier_header {
            s.push_str(", copier header");
        }
        s
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a 512 KiB LoROM image, FastROM, DSP, 2 KiB SRAM.
    pub fn synthetic() -> Vec<u8> {
        let mut d = vec![0u8; 512 * 1024];
        let h = 0x7FC0;
        d[h..h + 21].copy_from_slice(b"SYNTHETIC LOROM TEST ");
        d[h + 0x15] = 0x30;
        d[h + 0x16] = 0x03;
        d[h + 0x17] = 9;
        d[h + 0x18] = 1;
        d[h + 0x1C..h + 0x1E].copy_from_slice(&0x1234u16.to_le_bytes());
        d[h + 0x1E..h + 0x20].copy_from_slice(&(!0x1234u16).to_le_bytes());
        d[h + 0x3C..h + 0x3E].copy_from_slice(&0x8000u16.to_le_bytes());
        d
    }

    #[test]
    fn parses_valid() {
        let h = parse(&synthetic()).unwrap();
        assert_eq!(h.layout, SnesLayout::LoRom);
        assert!(h.fast_rom && !h.copier_header);
        assert_eq!(h.summary(), "LoROM, FastROM, DSP, ROM 512 KiB, SRAM 2 KiB");
    }

    #[test]
    fn copier_header_detected() {
        let mut d = vec![0u8; 512];
        d.extend(synthetic());
        let h = parse(&d).unwrap();
        assert!(h.copier_header);
        assert_eq!(h.layout, SnesLayout::LoRom);
    }

    #[test]
    fn rejects_and_truncated() {
        assert!(parse(&vec![0u8; 512 * 1024]).is_none());
        assert!(parse(&synthetic()[..0x7000]).is_none());
        assert!(parse(&[]).is_none());
    }
}
