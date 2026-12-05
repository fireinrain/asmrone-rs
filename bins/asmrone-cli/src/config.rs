//! Persistent CLI configuration (`~/.config/asmrone/config.toml`).

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Values persisted between runs. Every field is optional so a partial config
/// file is valid.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct FileConfig {
    pub mirror: Option<String>,
    pub base_url: Option<String>,
    pub proxy: Option<String>,
    pub timeout: Option<u64>,
    pub retries: Option<u32>,
    pub username: Option<String>,
    pub output_dir: Option<PathBuf>,
}

impl FileConfig {
    /// Default config path: `$XDG_CONFIG_HOME/asmrone/config.toml` or
    /// `~/.config/asmrone/config.toml`.
    pub fn default_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from(".config"))
            .join("asmrone")
            .join("config.toml")
    }

    /// Load a config file, returning defaults when it does not exist.
    pub fn load(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read config `{}`", path.display()))?;
        toml::from_str(&text)
            .with_context(|| format!("failed to parse config `{}`", path.display()))
    }

    /// Persist the config, creating parent directories as needed.
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create `{}`", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).context("failed to serialize config")?;
        std::fs::write(path, text)
            .with_context(|| format!("failed to write config `{}`", path.display()))?;
        Ok(())
    }

    /// Remember the username of the last successful login.
    pub fn remember_username(&mut self, username: &str, path: &PathBuf) -> Result<()> {
        self.username = Some(username.to_owned());
        self.save(path)
    }
}
