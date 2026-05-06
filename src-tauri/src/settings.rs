use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub analytics_enabled: bool,
    pub sounds_enabled: bool,
    pub remote_enabled: bool,
    pub permission_timeout_seconds: u64,
    pub enabled_agents: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            analytics_enabled: false,
            sounds_enabled: false,
            remote_enabled: false,
            permission_timeout_seconds: 120,
            enabled_agents: vec![
                "codex".to_string(),
                "claude".to_string(),
                "kimi".to_string(),
            ],
        }
    }
}

impl AppSettings {
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .map(|base| base.join("AgentIsland").join("settings.json"))
    }

    pub fn load() -> Self {
        Self::default_path()
            .and_then(|path| Self::load_from_path(&path).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::default_path().ok_or_else(|| "APPDATA not set".to_string())?;
        self.save_to_path(&path)
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| format!("read settings: {e}"))?;
        let value: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("parse settings: {e}"))?;
        Ok(Self {
            analytics_enabled: value
                .get("analytics_enabled")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            sounds_enabled: value
                .get("sounds_enabled")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            remote_enabled: value
                .get("remote_enabled")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            permission_timeout_seconds: value
                .get("permission_timeout_seconds")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(120),
            enabled_agents: value
                .get("enabled_agents")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect::<Vec<_>>()
                })
                .filter(|items| !items.is_empty())
                .unwrap_or_else(|| Self::default().enabled_agents),
        })
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| format!("serialize settings: {e}"))?;
        std::fs::write(path, raw).map_err(|e| format!("write settings: {e}"))
    }
}
