use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub bridge_ip: String,
    pub app_key: String,
    #[serde(default)]
    pub transition_ms: Option<u32>,
}

impl AppConfig {
    pub fn has_credentials(&self) -> bool {
        !self.bridge_ip.trim().is_empty() && !self.app_key.trim().is_empty()
    }

    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("hue-gpui").join("config.json"))
    }

    pub fn display_config_path() -> String {
        let Some(path) = Self::config_path() else {
            return "config.json".to_string();
        };
        #[cfg(not(target_os = "windows"))]
        if let Some(home) = dirs::home_dir()
            && let Ok(rel) = path.strip_prefix(&home)
        {
            return format!("~/{}", rel.display());
        }
        path.display().to_string()
    }

    /// Load config from disk, allowing `HUE_BRIDGE_IP` / `HUE_APP_KEY` env vars to override.
    pub fn load() -> Self {
        let mut cfg = Self::config_path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).ok())
            .unwrap_or_default();

        if let Ok(ip) = std::env::var("HUE_BRIDGE_IP")
            && !ip.trim().is_empty()
        {
            cfg.bridge_ip = ip.trim().to_string();
        }
        if let Ok(key) = std::env::var("HUE_APP_KEY")
            && !key.trim().is_empty()
        {
            cfg.app_key = key.trim().to_string();
        }

        cfg
    }

    pub fn save(&self) -> Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("failed to create config directory")?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json).with_context(|| format!("failed to write {}", path.display()))?;
        Ok(())
    }
}
