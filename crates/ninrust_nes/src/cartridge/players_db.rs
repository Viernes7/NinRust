//! Known player counts by CRC32 of PRG ROM followed by CHR ROM.
//!
//! The CRC is taken over the PRG and CHR data only (no header, no trainer).
//! To compute an entry: `crc32(&rom[16..16 + prg_len + chr_len])` for a ROM
//! without trainer. Entries must stay sorted by CRC (binary search).

/// `(crc32, players)`, sorted by CRC.
const ENTRIES: [(u32, u8); 1] = [
    // Micro Mages (needs a Four Score for 3 and 4 players).
    (0x4E6B_9078, 4),
];

/// Number of players for a game, if it is in the table.
pub fn lookup(crc32: u32) -> Option<u8> {
    ENTRIES
        .binary_search_by_key(&crc32, |e| e.0)
        .ok()
        .and_then(|i| ENTRIES.get(i))
        .map(|e| e.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted() {
        assert!(ENTRIES.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn lookup_hits_and_misses() {
        assert_eq!(lookup(0x4E6B_9078), Some(4));
        assert_eq!(lookup(0), None);
    }
}
