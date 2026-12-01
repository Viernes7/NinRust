//! User configuration stored in `%APPDATA%\NinRust\config.toml`.

pub mod keys;
pub mod keys_default;
pub mod migrate;
pub mod model;
pub mod net_cfg;
pub mod region;
pub mod storage;

pub use keys::{KeyMap, KeySystem, SystemKeys};
pub use model::{AudioConfig, Config, GameBoyKeys, InputConfig, PathsConfig, VideoConfig};
pub use net_cfg::NetConfig;
pub use region::RegionChoice;
pub use storage::save_now;
pub use storage::{LoadedConfig, load_or_create, parse_config, save_config};

#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_migrate;
