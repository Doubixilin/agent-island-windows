use super::{AgentAdapter, HookHealth, HookInstaller, InstallResult};
use crate::events::AgentSource;
use crate::hooks::{install, runtime, templates};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const SOURCE: &str = "codex";
const CODEX_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "Stop",
];

pub struct CodexAdapter;

impl CodexAdapter {
    fn hooks_json_path() -> Option<PathBuf> {
        let home = std::env::var_os("USERPROFILE")?;
        Some(PathBuf::from(&home).join(".codex").join("hooks.json"))
    }

    fn config_toml_path() -> Option<PathBuf> {
        let home = std::env::var_os("USERPROFILE")?;
        Some(PathBuf::from(&home).join(".codex").join("config.toml"))
    }

    fn ensure_json_file(path: &Path) -> Result<(), String> {
        if path.exists() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create .codex dir: {e}"))?;
        }
        fs::write(path, "{}").map_err(|e| format!("create hooks.json: {e}"))?;
        Ok(())
    }

    fn ensure_toml_file(path: &Path) -> Result<(), String> {
        if path.exists() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create .codex dir: {e}"))?;
        }
        fs::write(path, "").map_err(|e| format!("create config.toml: {e}"))?;
        Ok(())
    }

    fn read_json_config(path: &PathBuf) -> Result<Value, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read hooks.json: {e}"))?;
        serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("parse hooks.json: {e}"))
    }

    fn write_json_config(path: &PathBuf, value: &Value) -> Result<(), String> {
        let raw = serde_json::to_string_pretty(value)
            .map_err(|e| format!("serialize hooks.json: {e}"))?;
        fs::write(path, raw).map_err(|e| format!("write hooks.json: {e}"))
    }

    fn read_toml_config(path: &PathBuf) -> Result<toml::Value, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read config.toml: {e}"))?;
        if raw.trim().is_empty() {
            return Ok(toml::Value::Table(toml::value::Table::new()));
        }
        raw.parse::<toml::Value>()
            .map_err(|e| format!("parse config.toml: {e}"))
    }

    fn write_toml_config(path: &PathBuf, value: &toml::Value) -> Result<(), String> {
        let raw =
            toml::to_string_pretty(value).map_err(|e| format!("serialize config.toml: {e}"))?;
        fs::write(path, raw).map_err(|e| format!("write config.toml: {e}"))
    }

    fn install_hooks_into_value(value: Value) -> Value {
        templates::merge_managed_lifecycle_hooks(value, SOURCE, CODEX_EVENTS)
    }

    fn remove_hooks_from_value(value: &mut Value) -> usize {
        templates::remove_managed_lifecycle_hooks(value, SOURCE)
    }

    fn count_hooks_in_value(value: &Value) -> usize {
        templates::count_managed_lifecycle_hooks(value, SOURCE)
    }

    fn current_hooks_in_value(value: &Value) -> bool {
        templates::lifecycle_hooks_current(value, SOURCE, CODEX_EVENTS)
    }

    fn enable_codex_hooks_feature(value: &mut toml::Value) {
        if !value.is_table() {
            *value = toml::Value::Table(toml::value::Table::new());
        }
        let table = value.as_table_mut().expect("config is table");
        let features = table
            .entry("features".to_string())
            .or_insert_with(|| toml::Value::Table(toml::value::Table::new()));
        if !features.is_table() {
            *features = toml::Value::Table(toml::value::Table::new());
        }
        features
            .as_table_mut()
            .expect("features is table")
            .insert("codex_hooks".to_string(), toml::Value::Boolean(true));
    }

    fn codex_hooks_feature_enabled(value: &toml::Value) -> bool {
        value
            .get("features")
            .and_then(|features| features.get("codex_hooks"))
            .and_then(|flag| flag.as_bool())
            .unwrap_or(false)
    }
}

impl AgentAdapter for CodexAdapter {
    fn source(&self) -> AgentSource {
        AgentSource::Codex
    }

    fn detect_config_path(&self) -> Option<PathBuf> {
        Self::hooks_json_path()
            .filter(|p| p.exists())
            .or_else(|| Self::config_toml_path().filter(|p| p.exists()))
    }

    fn verify(&self) -> HookHealth {
        let config_path = self.detect_config_path();
        let (managed_present, hooks_current) =
            Self::hooks_json_path().map_or((false, false), |p| {
                if !p.exists() {
                    return (false, false);
                }
                Self::read_json_config(&p)
                    .map(|config| {
                        (
                            Self::count_hooks_in_value(&config) > 0,
                            Self::current_hooks_in_value(&config),
                        )
                    })
                    .unwrap_or((false, false))
            });
        let feature_enabled = Self::config_toml_path().map_or(false, |p| {
            p.exists()
                && Self::read_toml_config(&p)
                    .map(|config| Self::codex_hooks_feature_enabled(&config))
                    .unwrap_or(false)
        });
        let runtime_health = runtime::hook_runtime_health(AgentSource::Codex);
        let installed = hooks_current && feature_enabled && runtime_health.ready;
        let needs_repair = managed_present && (!hooks_current || !feature_enabled);
        HookHealth {
            source: AgentSource::Codex,
            installed,
            needs_repair,
            config_path,
            message: if installed {
                "Codex hooks installed and codex_hooks feature enabled".to_string()
            } else if hooks_current && feature_enabled {
                format!(
                    "Codex hooks installed and codex_hooks feature enabled but {}",
                    runtime_health.message
                )
            } else if hooks_current {
                "Codex hooks installed but codex_hooks feature is disabled".to_string()
            } else if managed_present {
                "Codex hooks are outdated; click Repair to refresh".to_string()
            } else {
                "Codex hooks not installed".to_string()
            },
        }
    }
}

impl HookInstaller for CodexAdapter {
    fn install(&self) -> InstallResult {
        if let Err(e) = runtime::ensure_hook_runtime(AgentSource::Codex) {
            return InstallResult::Error(e);
        }

        let hooks_path = match Self::hooks_json_path() {
            Some(p) => p,
            None => return InstallResult::Error("USERPROFILE not set".to_string()),
        };
        let config_path = match Self::config_toml_path() {
            Some(p) => p,
            None => return InstallResult::Error("USERPROFILE not set".to_string()),
        };

        if let Err(e) = Self::ensure_json_file(&hooks_path) {
            return InstallResult::Error(e);
        }
        if let Err(e) = Self::ensure_toml_file(&config_path) {
            return InstallResult::Error(e);
        }

        let hooks_config = match Self::read_json_config(&hooks_path) {
            Ok(config) => config,
            Err(e) => return InstallResult::Error(e),
        };
        let mut toml_config = match Self::read_toml_config(&config_path) {
            Ok(config) => config,
            Err(e) => return InstallResult::Error(e),
        };

        let already_installed = Self::current_hooks_in_value(&hooks_config)
            && Self::codex_hooks_feature_enabled(&toml_config);
        if already_installed {
            return InstallResult::AlreadyInstalled;
        }

        let backup =
            install::create_backup(&hooks_path).or_else(|| install::create_backup(&config_path));
        let merged_hooks = Self::install_hooks_into_value(hooks_config);
        Self::enable_codex_hooks_feature(&mut toml_config);
        let hook_count = Self::count_hooks_in_value(&merged_hooks);

        if let Err(e) = Self::write_json_config(&hooks_path, &merged_hooks) {
            return InstallResult::Error(e);
        }
        if let Err(e) = Self::write_toml_config(&config_path, &toml_config) {
            return InstallResult::Error(e);
        }

        InstallResult::Installed { hook_count, backup }
    }

    fn uninstall(&self) -> InstallResult {
        let hooks_path = match Self::hooks_json_path() {
            Some(p) if p.exists() => p,
            _ => return InstallResult::Uninstalled { removed: 0 },
        };

        let mut hooks_config = match Self::read_json_config(&hooks_path) {
            Ok(config) => config,
            Err(e) => return InstallResult::Error(e),
        };
        let removed = Self::remove_hooks_from_value(&mut hooks_config);
        match Self::write_json_config(&hooks_path, &hooks_config) {
            Ok(()) => InstallResult::Uninstalled { removed },
            Err(e) => InstallResult::Error(e),
        }
    }

    fn verify_hooks(&self) -> bool {
        let hooks_ok = Self::hooks_json_path().map_or(false, |p| {
            p.exists()
                && Self::read_json_config(&p)
                    .map(|config| Self::current_hooks_in_value(&config))
                    .unwrap_or(false)
        });
        let feature_ok = Self::config_toml_path().map_or(false, |p| {
            p.exists()
                && Self::read_toml_config(&p)
                    .map(|config| Self::codex_hooks_feature_enabled(&config))
                    .unwrap_or(false)
        });
        hooks_ok && feature_ok && runtime::hook_runtime_health(AgentSource::Codex).ready
    }

    fn repair(&self) -> InstallResult {
        if self.verify_hooks() {
            return InstallResult::AlreadyInstalled;
        }
        self.install()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn codex_install_uses_current_nested_hook_schema() {
        let config = json!({"hooks": {}});
        let merged = CodexAdapter::install_hooks_into_value(config);
        let session_start = merged["hooks"]["SessionStart"].as_array().unwrap();
        let command = session_start[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(command.contains("agent-island-bridge.exe"));
        assert!(command.contains(" --source codex --event SessionStart"));
        assert_eq!(session_start[0]["hooks"][0]["type"], "command");
    }

    #[test]
    fn codex_enables_feature_flag_in_config_toml() {
        let mut config = toml::Value::Table(toml::value::Table::new());
        CodexAdapter::enable_codex_hooks_feature(&mut config);
        assert!(CodexAdapter::codex_hooks_feature_enabled(&config));
    }

    #[test]
    fn codex_creates_hooks_json_if_missing() {
        let dir = TempDir::new().unwrap();
        let codex_dir = dir.path().join(".codex");
        let hooks_path = codex_dir.join("hooks.json");

        CodexAdapter::ensure_json_file(&hooks_path).unwrap();
        assert!(hooks_path.exists());
    }

    #[test]
    fn codex_install_into_new_hooks_file() {
        let dir = TempDir::new().unwrap();
        let codex_dir = dir.path().join(".codex");
        fs::create_dir_all(&codex_dir).unwrap();
        let hooks_path = codex_dir.join("hooks.json");
        fs::write(&hooks_path, "{}").unwrap();

        let config = CodexAdapter::read_json_config(&hooks_path).unwrap();
        let merged = CodexAdapter::install_hooks_into_value(config);
        CodexAdapter::write_json_config(&hooks_path, &merged).unwrap();
        assert_eq!(
            CodexAdapter::count_hooks_in_value(&merged),
            CODEX_EVENTS.len()
        );

        let raw = fs::read_to_string(&hooks_path).unwrap();
        assert!(raw.contains("agent-island-bridge.exe"));
        assert!(raw.contains(" --source codex "));
    }

    #[test]
    fn codex_reads_bom_prefixed_hooks_json() {
        let dir = TempDir::new().unwrap();
        let codex_dir = dir.path().join(".codex");
        fs::create_dir_all(&codex_dir).unwrap();
        let hooks_path = codex_dir.join("hooks.json");
        fs::write(&hooks_path, "\u{feff}{\"hooks\":{}}").unwrap();

        let config = CodexAdapter::read_json_config(&hooks_path).unwrap();

        assert!(config.get("hooks").is_some());
    }

    #[test]
    fn codex_uninstall_removes_managed() {
        let dir = TempDir::new().unwrap();
        let codex_dir = dir.path().join(".codex");
        fs::create_dir_all(&codex_dir).unwrap();
        let hooks_path = codex_dir.join("hooks.json");
        fs::write(
            &hooks_path,
            serde_json::to_string_pretty(&json!({"hooks": {
                "SessionStart": [
                    {"hooks": [{"type": "command", "command": "echo user"}]},
                    {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand abc # agent-island-hook.cmd codex SessionStart"}]}
                ],
                "Stop": [
                    {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand abc # agent-island-hook.cmd codex Stop"}]}
                ]
            }}))
            .unwrap(),
        )
        .unwrap();

        let mut config = CodexAdapter::read_json_config(&hooks_path).unwrap();
        let removed = CodexAdapter::remove_hooks_from_value(&mut config);
        CodexAdapter::write_json_config(&hooks_path, &config).unwrap();
        assert_eq!(removed, 2);

        let raw = fs::read_to_string(&hooks_path).unwrap();
        assert!(raw.contains("echo user"));
        assert!(!raw.contains("agent-island-hook.cmd"));
        assert!(!raw.contains("agent-island-bridge.exe"));
    }
}
