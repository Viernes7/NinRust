//! Work done before the window exists: paths, log file and configuration.

use std::path::PathBuf;

use super::messages::Messages;
use crate::config::{Config, load_or_create};
use crate::storage::paths::AppPaths;
use crate::{logging, texts};

/// Paths and configuration loaded before the window exists.
pub struct Preflight {
    /// Application folders.
    pub paths: AppPaths,
    /// Loaded (or default) configuration.
    pub config: Config,
    /// Problems found while loading.
    pub messages: Messages,
}

/// Loads paths, log file and configuration; problems become messages.
pub fn prepare() -> Preflight {
    let mut messages = Messages::new();
    let mut paths = match AppPaths::from_env() {
        Ok(p) => p,
        Err(e) => {
            messages.error(e.to_string());
            AppPaths::with_root(std::env::temp_dir().join(texts::APP_NAME))
        }
    };
    if let Err(e) = paths.ensure_dirs() {
        messages.error(e.to_string());
    }
    if let Err(e) = logging::init_file(&paths.logs_dir()) {
        messages.error(e.to_string());
    }
    let config = match load_or_create(&paths.config_file()) {
        Ok(loaded) => {
            for w in loaded.warnings {
                messages.warn(w);
            }
            loaded.config
        }
        Err(e) => {
            messages.error(e.to_string());
            Config::default()
        }
    };
    if !config.paths.saves_dir.trim().is_empty() {
        paths.set_saves_dir(PathBuf::from(&config.paths.saves_dir));
    }
    Preflight {
        paths,
        config,
        messages,
    }
}
