//! Optional password check: HMAC-SHA256 challenge-response with a salt.
//! The password is never stored or logged.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use super::proto::Challenge;
use crate::error::{AppError, AppResult};

type HmacSha256 = Hmac<Sha256>;

/// Whether this build can protect games with a password.
pub fn password_supported() -> bool {
    true
}

fn random16() -> AppResult<[u8; 16]> {
    let mut out = [0u8; 16];
    getrandom::fill(&mut out)
        .map_err(|e| AppError::Usage(format!("Random source unavailable: {e}")))?;
    Ok(out)
}

/// Creates a challenge with a fresh random salt and nonce.
pub fn new_challenge() -> AppResult<Challenge> {
    Ok(Challenge {
        salt: random16()?,
        nonce: random16()?,
    })
}

fn mac_for(password: &str, c: &Challenge, rom_crc: u32, seat_request: u8) -> HmacSha256 {
    let mut key = Sha256::new();
    key.update(c.salt);
    key.update(password.as_bytes());
    let key = key.finalize();
    // HMAC accepts keys of any length, so this cannot fail.
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&key)
        .unwrap_or_else(|_| unreachable!("HMAC accepts any key length"));
    mac.update(&c.nonce);
    mac.update(&rom_crc.to_le_bytes());
    mac.update(&[seat_request]);
    mac
}

/// `HMAC-SHA256(SHA256(salt || password), nonce || rom_crc || seat_request)`.
pub fn compute_mac(password: &str, c: &Challenge, rom_crc: u32, seat_request: u8) -> [u8; 32] {
    mac_for(password, c, rom_crc, seat_request)
        .finalize()
        .into_bytes()
        .into()
}

/// Checks a proof in constant time.
pub fn verify_mac(
    password: &str,
    c: &Challenge,
    rom_crc: u32,
    seat_request: u8,
    mac: &[u8; 32],
) -> bool {
    mac_for(password, c, rom_crc, seat_request)
        .verify_slice(mac)
        .is_ok()
}
