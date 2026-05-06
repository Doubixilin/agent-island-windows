use crate::events::AgentSource;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Install state persisted under %APPDATA%\AgentIsland\install-state.json
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallEntry {
    pub source: AgentSource,
    pub config_path: String,
    pub backup_path: Option<String>,
    pub installed_at_ms: i64,
    pub hook_count: usize,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct InstallState {
    pub entries: BTreeMap<String, InstallEntry>, // keyed by AgentSource name
}

fn install_state_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let dir = PathBuf::from(appdata).join("AgentIsland");
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join("install-state.json"))
}

pub fn load_install_state() -> InstallState {
    let path = match install_state_path() {
        Some(p) => p,
        None => return InstallState::default(),
    };
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_install_state(state: &InstallState) {
    let path = match install_state_path() {
        Some(p) => p,
        None => return,
    };
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(&path, json);
    }
}

// ---------------------------------------------------------------------------
// Backup helpers
// ---------------------------------------------------------------------------

pub fn create_backup(path: &Path) -> Option<PathBuf> {
    if !path.exists() {
        return None; // nothing to back up
    }
    let timestamp_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let backup = crate::hooks::backup::backup_path_for(path, timestamp_ms);
    fs::copy(path, &backup).ok()?;
    Some(backup)
}

// ---------------------------------------------------------------------------
// Install / uninstall / verify / repair for JSON array-based hooks
// ---------------------------------------------------------------------------

/// Insert a managed hook entry into a JSON config file that uses a `"hooks"` array.
/// Returns the number of managed entries now present.
pub fn install_json_array_hooks(
    config_path: &Path,
    key: &str,
    managed_entry: &Value,
) -> Result<usize, String> {
    let raw = fs::read_to_string(config_path).map_err(|e| format!("read config: {e}"))?;
    let original: Value =
        serde_json::from_str(&raw).map_err(|e| format!("parse config json: {e}"))?;

    let merged =
        crate::hooks::templates::merge_managed_json_array(original, key, managed_entry.clone());

    let new_raw =
        serde_json::to_string_pretty(&merged).map_err(|e| format!("serialize config: {e}"))?;
    fs::write(config_path, new_raw).map_err(|e| format!("write config: {e}"))?;
    Ok(count_managed_entries(&merged, key))
}

/// Remove all managed entries (entries whose "name" starts with "agent-island-managed")
/// from a JSON array key. Returns the number of entries removed.
pub fn uninstall_json_array_hooks(config_path: &Path, key: &str) -> Result<usize, String> {
    let raw = fs::read_to_string(config_path).map_err(|e| format!("read config: {e}"))?;
    let mut config: Value =
        serde_json::from_str(&raw).map_err(|e| format!("parse config json: {e}"))?;

    let removed = remove_managed_entries(&mut config, key);
    let new_raw =
        serde_json::to_string_pretty(&config).map_err(|e| format!("serialize config: {e}"))?;
    fs::write(config_path, new_raw).map_err(|e| format!("write config: {e}"))?;
    Ok(removed)
}

/// Verify that at least one managed entry exists in the hooks array.
pub fn verify_json_array_hooks(config_path: &Path, key: &str) -> bool {
    let raw = match fs::read_to_string(config_path) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let config: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return false,
    };
    count_managed_entries(&config, key) > 0
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn count_managed_entries(config: &Value, key: &str) -> usize {
    config
        .get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|item| {
                    item.get("name")
                        .and_then(Value::as_str)
                        .map(|n| n.starts_with("agent-island-managed"))
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0)
}

fn remove_managed_entries(config: &mut Value, key: &str) -> usize {
    let arr = match config.get_mut(key).and_then(|v| v.as_array_mut()) {
        Some(a) => a,
        None => return 0,
    };
    let before = arr.len();
    arr.retain(|item| {
        !item
            .get("name")
            .and_then(Value::as_str)
            .map(|n| n.starts_with("agent-island-managed"))
            .unwrap_or(false)
    });
    before - arr.len()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use tempfile::TempDir;

    fn temp_config(dir: &TempDir, name: &str, content: &Value) -> PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, serde_json::to_string_pretty(content).unwrap()).unwrap();
        path
    }

    #[test]
    fn install_adds_managed_entry() {
        let dir = TempDir::new().unwrap();
        let config_path = temp_config(
            &dir,
            "settings.json",
            &json!({"hooks": [{"name": "user-hook", "command": "echo hi"}]}),
        );

        let managed =
            json!({"name": "agent-island-managed-claude", "command": "bridge --source claude"});
        let count = install_json_array_hooks(&config_path, "hooks", &managed).unwrap();
        assert_eq!(count, 1);

        let raw = fs::read_to_string(&config_path).unwrap();
        assert!(raw.contains("user-hook"));
        assert!(raw.contains("agent-island-managed-claude"));
    }

    #[test]
    fn install_is_idempotent() {
        let dir = TempDir::new().unwrap();
        let config_path = temp_config(&dir, "settings.json", &json!({"hooks": []}));

        let managed =
            json!({"name": "agent-island-managed-claude", "command": "bridge --source claude"});
        install_json_array_hooks(&config_path, "hooks", &managed).unwrap();
        install_json_array_hooks(&config_path, "hooks", &managed).unwrap();

        let raw = fs::read_to_string(&config_path).unwrap();
        let config: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(count_managed_entries(&config, "hooks"), 1);
    }

    #[test]
    fn uninstall_removes_only_managed() {
        let dir = TempDir::new().unwrap();
        let config_path = temp_config(
            &dir,
            "settings.json",
            &json!({"hooks": [
                {"name": "user-hook", "command": "echo hi"},
                {"name": "agent-island-managed-claude", "command": "bridge --source claude"}
            ]}),
        );

        let removed = uninstall_json_array_hooks(&config_path, "hooks").unwrap();
        assert_eq!(removed, 1);

        let raw = fs::read_to_string(&config_path).unwrap();
        assert!(raw.contains("user-hook"));
        assert!(!raw.contains("agent-island-managed-claude"));
    }

    #[test]
    fn verify_detects_managed_hooks() {
        let dir = TempDir::new().unwrap();
        let config_path = temp_config(
            &dir,
            "settings.json",
            &json!({"hooks": [
                {"name": "agent-island-managed-claude", "command": "bridge --source claude"}
            ]}),
        );
        assert!(verify_json_array_hooks(&config_path, "hooks"));
    }

    #[test]
    fn verify_returns_false_when_no_managed() {
        let dir = TempDir::new().unwrap();
        let config_path = temp_config(
            &dir,
            "settings.json",
            &json!({"hooks": [{"name": "user-hook", "command": "echo hi"}]}),
        );
        assert!(!verify_json_array_hooks(&config_path, "hooks"));
    }

    #[test]
    fn backup_creates_timestamped_copy() {
        let dir = TempDir::new().unwrap();
        let config_path = temp_config(&dir, "settings.json", &json!({"key": "value"}));
        let backup = create_backup(&config_path).unwrap();
        assert!(backup.exists());
        let name = backup.file_name().unwrap().to_str().unwrap();
        assert!(name.contains("agent-island.backup."));
    }

    #[test]
    fn install_state_roundtrips() {
        let mut state = InstallState::default();
        state.entries.insert(
            "claude".to_string(),
            InstallEntry {
                source: AgentSource::Claude,
                config_path: r"C:\Users\test\.claude\settings.json".to_string(),
                backup_path: None,
                installed_at_ms: 1777953600000,
                hook_count: 1,
            },
        );
        let json = serde_json::to_string(&state).unwrap();
        let restored: InstallState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.entries.len(), 1);
    }
}
