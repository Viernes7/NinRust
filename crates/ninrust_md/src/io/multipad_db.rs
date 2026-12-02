//! Detection of the four-player adapter a game expects.
//!
//! The cartridge header I/O support field (offset 0x190) lists the supported
//! peripherals; the character `4` declares the Sega Team Player. EA's 4-Way
//! Play has no header code, so those games are listed by product number.

use super::multipad::AdapterKind;

/// Product numbers (header offset 0x180) of games that use the EA 4-Way Play
/// without declaring it in the header. Spaces and the `-NN` suffix are ignored.
pub const FOUR_WAY_PRODUCTS: [&str; 1] = ["MK-1573"]; // Mega Bomberman

/// Adapter the game uses, from the header I/O support field and product number.
pub fn adapter_for(io_support: &str, product_code: &str) -> Option<AdapterKind> {
    let code: String = product_code
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if FOUR_WAY_PRODUCTS.iter().any(|p| code.contains(p)) {
        Some(AdapterKind::FourWayPlay)
    } else if io_support.contains('4') {
        Some(AdapterKind::TeamPlayer)
    } else {
        None
    }
}
