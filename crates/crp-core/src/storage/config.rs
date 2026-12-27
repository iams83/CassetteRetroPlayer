use crate::model::DeckSettings;
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};

/// Persists `DeckSettings` as TOML in the OS-standard config directory.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn default_path() -> PathBuf {
        ProjectDirs::from("io", "cassetteplayer", "CassetteRetroPlayer")
            .map(|dirs| dirs.config_dir().join("config.toml"))
            .unwrap_or_else(|| PathBuf::from("cassette-retro-player.toml"))
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> DeckSettings {
        match fs::read_to_string(&self.path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => DeckSettings::default(),
        }
    }

    pub fn save(&self, settings: &DeckSettings) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = toml::to_string_pretty(settings)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&self.path, body)
    }
}
