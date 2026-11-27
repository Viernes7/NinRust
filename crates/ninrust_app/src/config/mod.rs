//! User configuration stored in `%APPDATA%\NinRust\config.toml`.

pub mod model;
pub mod region;
pub mod storage;

pub use model::{AudioConfig, Config, GameBoyKeys, InputConfig, PathsConfig, VideoConfig};
pub use region::RegionChoice;
pub use storage::{LoadedConfig, load_or_create, parse_config, save_config};
