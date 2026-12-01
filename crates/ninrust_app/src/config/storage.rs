//! Loading and saving the configuration file.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::model::Config;
use crate::error::{AppError, AppResult};
use crate::storage::atomic::write_atomic;
use crate::storage::paths::AppPaths;

/// A configuration plus any warnings produced while loading it.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedConfig {
    /// The usable configuration.
    pub config: Config,
    /// Human-readable warnings.
    pub warnings: Vec<String>,
}

/// Parses TOML text; the error is the TOML error text.
pub fn parse_config(text: &str) -> Result<Config, String> {
    let mut config = toml::from_str::<Config>(text).map_err(|e| e.to_string())?;
    if let Ok(raw) = text.parse::<toml::Table>() {
        super::migrate::migrate(&mut config, &raw);
    }
    config.input.fill_defaults();
    Ok(config)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_owned();
    os.push(suffix);
    PathBuf::from(os)
}

/// Loads the configuration, creating or repairing the file when needed.
pub fn load_or_create(path: &Path) -> AppResult<LoadedConfig> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let config = Config::default();
            save_config(path, &config)?;
            return Ok(LoadedConfig {
                config,
                warnings: Vec::new(),
            });
        }
        Err(e) => return Err(AppError::io(path, e)),
    };
    match parse_config(&text) {
        Ok(mut config) => {
            let warnings = config.sanitize();
            Ok(LoadedConfig { config, warnings })
        }
        Err(reason) => {
            let backup = with_suffix(path, ".bak");
            std::fs::copy(path, &backup).map_err(|e| AppError::io(&backup, e))?;
            let config = Config::default();
            save_config(path, &config)?;
            let warning = format!(
                "The configuration file is invalid and was replaced with defaults. \
                 A backup was kept at {}: {reason}",
                backup.display()
            );
            Ok(LoadedConfig {
                config,
                warnings: vec![warning],
            })
        }
    }
}

/// Writes the configuration atomically (temp file, then rename).
pub fn save_config(path: &Path, config: &Config) -> AppResult<()> {
    let text = toml::to_string_pretty(config).map_err(|e| AppError::Config(e.to_string()))?;
    write_atomic(path, text.as_bytes())
}

/// Saves the configuration to its place in the application folders.
pub fn save_now(config: &Config, paths: &AppPaths) -> AppResult<()> {
    save_config(&paths.config_file(), config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join("ninrust-tests")
            .join(format!("cfg-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn example_matches_defaults() {
        let text = include_str!("../../../../config.example.toml");
        assert_eq!(parse_config(text).unwrap(), Config::default());
    }

    #[test]
    fn empty_partial_and_unknown() {
        assert_eq!(parse_config("").unwrap(), Config::default());
        let c = parse_config("[video]\nscale = 5\n").unwrap();
        let mut expected = Config::default();
        expected.video.scale = 5;
        assert_eq!(c, expected);
        let c = parse_config("foo = 1\n[video]\nzzz = 2\n[other]\nx = 1\n").unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn sanitize_clamps() {
        let mut c = Config::default();
        assert!(c.sanitize().is_empty());
        c.video.scale = 0;
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.video.scale, 1);
        c.video.scale = 20;
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.video.scale, 8);
        c.audio.volume = 3.0;
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.audio.volume, 1.0);
        c.audio.volume = -1.0;
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.audio.volume, 0.0);
        c.audio.volume = f32::NAN;
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.audio.volume, 0.8);
        c.audio.latency_ms = 5;
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.audio.latency_ms, 20);
        c.input.gameboy.a = " ".to_string();
        assert_eq!(c.sanitize().len(), 1);
        assert_eq!(c.input.gameboy.a, "X");
        c.input.gameboy.l = String::new();
        c.input.gameboy.r = " ".to_string();
        assert_eq!(c.sanitize().len(), 2);
        assert_eq!(
            (c.input.gameboy.l.as_str(), c.input.gameboy.r.as_str()),
            ("A", "S")
        );
    }

    #[test]
    fn old_config_without_shoulder_keys_loads_defaults() {
        let path = dir("old-keys").join("config.toml");
        std::fs::write(
            &path,
            "[input.gameboy]
a = \"Q\"
",
        )
        .unwrap();
        let loaded = load_or_create(&path).unwrap();
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.config.input.gameboy.a, "Q");
        assert_eq!(loaded.config.input.gameboy.l, "A");
        assert_eq!(loaded.config.input.gameboy.r, "S");
        assert_eq!(loaded.config.input.gameboy.c, "C");
        assert_eq!(loaded.config.input.gameboy.z, "D");
    }

    #[test]
    fn missing_file_is_created() {
        let path = dir("missing").join("config.toml");
        let loaded = load_or_create(&path).unwrap();
        assert!(loaded.warnings.is_empty());
        assert!(path.is_file());
        let again = load_or_create(&path).unwrap();
        assert_eq!(again.config, Config::default());
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        for (n, bad) in [("a", "[video]\nscale = \"big\"\n"), ("b", "[[[")] {
            let path = dir(&format!("corrupt-{n}")).join("config.toml");
            std::fs::write(&path, bad).unwrap();
            let loaded = load_or_create(&path).unwrap();
            assert_eq!(loaded.config, Config::default());
            assert_eq!(loaded.warnings.len(), 1);
            assert!(loaded.warnings[0].contains("config.toml.bak"));
            let bak = with_suffix(&path, ".bak");
            assert_eq!(std::fs::read_to_string(bak).unwrap(), bad);
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(parse_config(&text).is_ok());
        }
    }

    #[test]
    fn out_of_range_file_is_clamped() {
        let path = dir("range").join("config.toml");
        std::fs::write(&path, "[video]\nscale = 9\n").unwrap();
        let loaded = load_or_create(&path).unwrap();
        assert_eq!(loaded.config.video.scale, 8);
        assert_eq!(loaded.warnings.len(), 1);
    }

    #[test]
    fn save_load_round_trip() {
        let path = dir("round").join("config.toml");
        let mut c = Config::default();
        c.video.scale = 6;
        c.audio.muted = true;
        c.paths.saves_dir = "C:\\Saves".to_string();
        c.input.gameboy.start = "Space".to_string();
        c.input.gameboy.l = "Q".to_string();
        c.input.gameboy.r = "W".to_string();
        save_config(&path, &c).unwrap();
        let loaded = load_or_create(&path).unwrap();
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.config, c);
    }
}
