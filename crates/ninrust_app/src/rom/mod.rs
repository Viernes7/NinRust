//! ROM loading: files, ZIP archives and system detection.

pub mod detect;
pub mod header_gb;
pub mod header_gba;
pub mod header_md;
pub mod header_nes;
pub mod header_snes;
pub mod loader;
pub mod region;
pub mod zip_reader;

pub use detect::{CartridgeHeader, detect, is_supported_extension};
pub use loader::{LoadedRom, load_rom, load_rom_from_bytes};
pub use zip_reader::extract_rom;
