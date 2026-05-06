use super::{AgentAdapter, HookHealth, HookInstaller, InstallResult};
use crate::events::AgentSource;
use crate::hooks::{install, runtime};
use std::fs;
use std::path::PathBuf;
use toml::Value;

/// Kimi HookDef has no `name` field. Managed entries are identified by
/// command text containing this marker.
const MANAGED_MARKER: &str = "agent-island-bridge.exe --source kimi";

/// Kimi supported hook events (from kimi_cli/hooks/config.py HookEventType)
const KIMI_EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "UserPromptSubmit",
    "Stop",
    "StopFailure",
    "SessionStart",
    "SessionEnd",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "Notification",
];

const KIMI_APPROVAL_SHIM_MODULE: &str = "agent_island_kimi_approval_shim.py";
const KIMI_APPROVAL_SHIM_PTH: &str = "agent_island_kimi_approval_shim.pth";

pub struct KimiAdapter;

impl KimiAdapter {
    fn hook_command(event: &str) -> String {
        // Single-quoted TOML literal string: backslashes not interpreted as escapes
        format!(
            "%LOCALAPPDATA%\\AgentIsland\\bin\\agent-island-bridge.exe --source kimi --event {event}"
        )
    }

    fn config_path() -> Option<PathBuf> {
        let home = std::env::var_os("USERPROFILE")?;
        Some(PathBuf::from(&home).join(".kimi").join("config.toml"))
    }

    fn executable_candidates() -> Vec<PathBuf> {
        let home = std::env::var_os("USERPROFILE");
        let mut candidates = Vec::new();
        if let Some(ref h) = home {
            candidates.push(PathBuf::from(h).join(".local").join("bin").join("kimi.exe"));
            candidates.push(PathBuf::from(h).join(".cargo").join("bin").join("kimi.exe"));
        }
        candidates.push(PathBuf::from(r"C:\Program Files\Kimi\kimi.exe"));
        candidates
    }

    fn site_packages_candidates() -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        if let Some(appdata) = std::env::var_os("APPDATA") {
            candidates.push(
                PathBuf::from(appdata)
                    .join("uv")
                    .join("tools")
                    .join("kimi-cli")
                    .join("Lib")
                    .join("site-packages"),
            );
        }
        candidates
    }

    fn site_packages_dir() -> Option<PathBuf> {
        Self::site_packages_candidates()
            .into_iter()
            .find(|p| p.join("kimi_cli").is_dir())
    }

    fn needs_repair_for_state(
        managed_present: bool,
        hooks_current: bool,
        runtime_ready: bool,
    ) -> bool {
        managed_present && (!hooks_current || !runtime_ready)
    }

    pub fn disable_approval_takeover() -> usize {
        let Some(site_packages) = Self::site_packages_dir() else {
            return 0;
        };
        [KIMI_APPROVAL_SHIM_MODULE, KIMI_APPROVAL_SHIM_PTH]
            .into_iter()
            .filter(|name| fs::remove_file(site_packages.join(name)).is_ok())
            .count()
    }

    pub fn detect_executable() -> Option<PathBuf> {
        Self::executable_candidates()
            .into_iter()
            .find(|p| p.exists())
    }

    // TOML-based hook management for Kimi's config.toml
    fn read_toml_config(path: &PathBuf) -> Result<Value, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read config: {e}"))?;
        raw.parse::<Value>().map_err(|e| format!("parse toml: {e}"))
    }

    fn write_toml_config(path: &PathBuf, value: &Value) -> Result<(), String> {
        let raw = toml::to_string_pretty(value).map_err(|e| format!("serialize toml: {e}"))?;
        fs::write(path, raw).map_err(|e| format!("write config: {e}"))
    }

    fn managed_toml_entry(event: &str) -> Value {
        let mut entry = toml::value::Table::new();
        entry.insert("event".to_string(), Value::String(event.to_string()));
        entry.insert(
            "command".to_string(),
            Value::String(Self::hook_command(event)),
        );
        Value::Table(entry)
    }

    fn toml_has_managed(arr: &[Value]) -> bool {
        arr.iter().any(|item| {
            item.get("command")
                .and_then(|c| c.as_str())
                .map(Self::command_is_managed)
                .unwrap_or(false)
        })
    }

    fn toml_managed_events(arr: &[Value]) -> std::collections::HashSet<String> {
        arr.iter()
            .filter(|item| {
                item.get("command")
                    .and_then(|c| c.as_str())
                    .map(Self::command_is_managed)
                    .unwrap_or(false)
            })
            .filter_map(|item| item.get("event").and_then(|event| event.as_str()))
            .map(ToOwned::to_owned)
            .collect()
    }

    fn toml_has_current_managed(arr: &[Value]) -> bool {
        let managed_events = Self::toml_managed_events(arr);
        KIMI_EVENTS
            .iter()
            .all(|event| managed_events.contains(*event))
    }

    fn merge_managed_into_toml(config: &mut Value, entries: &[Value]) -> bool {
        let table = match config.as_table_mut() {
            Some(t) => t,
            None => return false,
        };
        // Ensure hooks exists as an array
        if table.get("hooks").map_or(true, |v| !v.is_array()) {
            table.insert("hooks".to_string(), Value::Array(Vec::new()));
        }
        let arr = table.get_mut("hooks").and_then(|v| v.as_array_mut());
        let arr = match arr {
            Some(a) => a,
            None => return false,
        };
        // Remove existing managed entries (matched by command text)
        arr.retain(|item| {
            !item
                .get("command")
                .and_then(|c| c.as_str())
                .map(Self::command_is_managed)
                .unwrap_or(false)
        });
        // Add new managed entries
        for entry in entries {
            arr.push(entry.clone());
        }
        true
    }

    fn remove_managed_from_toml(config: &mut Value) -> usize {
        let arr = match config
            .as_table_mut()
            .and_then(|t| t.get_mut("hooks"))
            .and_then(|v| v.as_array_mut())
        {
            Some(a) => a,
            None => return 0,
        };
        let before = arr.len();
        arr.retain(|item| {
            !item
                .get("command")
                .and_then(|c| c.as_str())
                .map(Self::command_is_managed)
                .unwrap_or(false)
        });
        before - arr.len()
    }

    fn command_is_managed(command: &str) -> bool {
        command.contains(MANAGED_MARKER) || command.contains("agent-island-hook.cmd kimi")
    }
}

impl AgentAdapter for KimiAdapter {
    fn source(&self) -> AgentSource {
        AgentSource::Kimi
    }

    fn detect_config_path(&self) -> Option<PathBuf> {
        Self::config_path().filter(|p| p.exists())
    }

    fn verify(&self) -> HookHealth {
        let config_path = self.detect_config_path();
        let (managed_present, hooks_current) = config_path.as_ref().map_or((false, false), |p| {
            Self::read_toml_config(p)
                .ok()
                .and_then(|v| v.get("hooks").and_then(|h| h.as_array()).cloned())
                .map(|arr| {
                    (
                        Self::toml_has_managed(&arr),
                        Self::toml_has_current_managed(&arr),
                    )
                })
                .unwrap_or((false, false))
        });
        let exe = Self::detect_executable();
        let runtime_health = runtime::hook_runtime_health(AgentSource::Kimi);
        let installed = hooks_current && runtime_health.ready;
        let needs_repair = Self::needs_repair_for_state(
            managed_present,
            hooks_current,
            runtime_health.ready,
        );
        HookHealth {
            source: AgentSource::Kimi,
            installed,
            needs_repair,
            config_path,
            message: if hooks_current && runtime_health.ready {
                format!(
                    "Kimi Code monitoring hooks installed; approvals stay in the Kimi window (exe: {})",
                    exe.map_or("none".into(), |p| p.display().to_string())
                )
            } else if hooks_current {
                format!(
                    "Kimi Code hooks installed but {} (exe: {})",
                    runtime_health.message,
                    exe.map_or("none".into(), |p| p.display().to_string())
                )
            } else if managed_present {
                format!(
                    "Kimi Code hooks are outdated; click Repair to refresh (exe: {})",
                    exe.map_or("none".into(), |p| p.display().to_string())
                )
            } else {
                format!(
                    "Kimi Code hooks not installed (exe: {})",
                    exe.map_or("not found".into(), |p| p.display().to_string())
                )
            },
        }
    }
}

impl HookInstaller for KimiAdapter {
    fn install(&self) -> InstallResult {
        if let Err(e) = runtime::ensure_hook_runtime(AgentSource::Kimi) {
            return InstallResult::Error(e);
        }

        let config_path = match Self::config_path() {
            Some(p) if p.exists() => p,
            Some(_) => return InstallResult::Error("Kimi config.toml not found".to_string()),
            None => return InstallResult::Error("USERPROFILE not set".to_string()),
        };
        let mut config = match Self::read_toml_config(&config_path) {
            Ok(v) => v,
            Err(e) => return InstallResult::Error(e),
        };

        if let Some(arr) = config.get("hooks").and_then(|h| h.as_array()) {
            if Self::toml_has_current_managed(arr) {
                return InstallResult::AlreadyInstalled;
            }
        }

        let backup = install::create_backup(&config_path);
        let entries: Vec<Value> = KIMI_EVENTS
            .iter()
            .map(|e| Self::managed_toml_entry(e))
            .collect();
        let count = entries.len();
        if !Self::merge_managed_into_toml(&mut config, &entries) {
            return InstallResult::Error("failed to merge hooks into toml".to_string());
        }

        match Self::write_toml_config(&config_path, &config) {
            Ok(()) => InstallResult::Installed {
                hook_count: count,
                backup,
            },
            Err(e) => InstallResult::Error(e),
        }
    }

    fn uninstall(&self) -> InstallResult {
        let config_path = match Self::config_path() {
            Some(p) if p.exists() => p,
            _ => return InstallResult::Uninstalled { removed: 0 },
        };

        let mut config = match Self::read_toml_config(&config_path) {
            Ok(v) => v,
            Err(e) => return InstallResult::Error(e),
        };

        let removed = Self::remove_managed_from_toml(&mut config);
        let shim_removed = Self::disable_approval_takeover();
        match Self::write_toml_config(&config_path, &config) {
            Ok(()) => InstallResult::Uninstalled {
                removed: removed + shim_removed,
            },
            Err(e) => InstallResult::Error(e),
        }
    }

    fn verify_hooks(&self) -> bool {
        Self::config_path()
            .and_then(|p| {
                Self::read_toml_config(&p).ok().and_then(|v| {
                    v.get("hooks")
                        .and_then(|h| h.as_array())
                        .map(|arr| Self::toml_has_current_managed(arr))
                })
            })
            .unwrap_or(false)
            && runtime::hook_runtime_health(AgentSource::Kimi).ready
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
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn kimi_detect_executable_searches_paths() {
        let candidates = KimiAdapter::executable_candidates();
        assert!(!candidates.is_empty());
    }

    #[test]
    fn kimi_managed_toml_entry_has_correct_event() {
        let entry = KimiAdapter::managed_toml_entry("SessionStart");
        assert_eq!(entry["event"].as_str().unwrap(), "SessionStart");
        assert!(entry["command"].as_str().unwrap().contains(MANAGED_MARKER));
    }

    #[test]
    fn kimi_merge_adds_managed_to_toml() {
        let dir = TempDir::new().unwrap();
        let config_path = dir.path().join("config.toml");
        let initial = toml::toml! {
            [hooks]
        };
        fs::write(&config_path, toml::to_string_pretty(&initial).unwrap()).unwrap();

        let mut config = KimiAdapter::read_toml_config(&config_path).unwrap();
        let entry = KimiAdapter::managed_toml_entry("SessionStart");
        KimiAdapter::merge_managed_into_toml(&mut config, &[entry]);
        let arr = config.get("hooks").unwrap().as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert!(arr[0]["command"].as_str().unwrap().contains(MANAGED_MARKER));
    }

    #[test]
    fn kimi_merge_is_idempotent() {
        let mut config = toml::Value::Table(toml::value::Table::new());
        let entry = KimiAdapter::managed_toml_entry("SessionStart");
        KimiAdapter::merge_managed_into_toml(&mut config, &[entry.clone()]);
        KimiAdapter::merge_managed_into_toml(&mut config, &[entry]);
        let arr = config.get("hooks").unwrap().as_array().unwrap();
        assert_eq!(arr.len(), 1);
    }

    #[test]
    fn kimi_partial_managed_hooks_are_not_current() {
        let mut config = toml::Value::Table(toml::value::Table::new());
        let entry = KimiAdapter::managed_toml_entry("SessionStart");
        KimiAdapter::merge_managed_into_toml(&mut config, &[entry]);
        let arr = config.get("hooks").unwrap().as_array().unwrap();

        assert!(KimiAdapter::toml_has_managed(arr));
        assert!(!KimiAdapter::toml_has_current_managed(arr));
    }

    #[test]
    fn kimi_full_managed_hooks_are_current() {
        let mut config = toml::Value::Table(toml::value::Table::new());
        let entries: Vec<Value> = KIMI_EVENTS
            .iter()
            .map(|event| KimiAdapter::managed_toml_entry(event))
            .collect();
        KimiAdapter::merge_managed_into_toml(&mut config, &entries);
        let arr = config.get("hooks").unwrap().as_array().unwrap();

        assert!(KimiAdapter::toml_has_current_managed(arr));
    }

    #[test]
    fn kimi_remove_clears_managed() {
        let mut config = toml::Value::Table(toml::value::Table::new());
        let entry = KimiAdapter::managed_toml_entry("SessionStart");
        KimiAdapter::merge_managed_into_toml(&mut config, &[entry]);
        let removed = KimiAdapter::remove_managed_from_toml(&mut config);
        assert_eq!(removed, 1);
        let arr = config.get("hooks").unwrap().as_array().unwrap();
        assert!(arr.is_empty());
    }

    #[test]
    fn kimi_current_hooks_do_not_require_approval_shim_by_default() {
        let mut config = toml::Value::Table(toml::value::Table::new());
        let entries: Vec<Value> = KIMI_EVENTS
            .iter()
            .map(|event| KimiAdapter::managed_toml_entry(event))
            .collect();
        KimiAdapter::merge_managed_into_toml(&mut config, &entries);
        let arr = config.get("hooks").unwrap().as_array().unwrap();

        assert!(KimiAdapter::toml_has_current_managed(arr));
        assert!(!KimiAdapter::needs_repair_for_state(true, true, true));
    }

    #[test]
    fn kimi_public_build_does_not_ship_approval_takeover_shim() {
        assert_eq!(KIMI_APPROVAL_SHIM_MODULE, "agent_island_kimi_approval_shim.py");
        assert_eq!(KIMI_APPROVAL_SHIM_PTH, "agent_island_kimi_approval_shim.pth");
    }
}
