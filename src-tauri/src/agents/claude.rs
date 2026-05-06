use super::{AgentAdapter, HookHealth, HookInstaller, InstallResult};
use crate::events::AgentSource;
use crate::hooks::{install, runtime, templates};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

const SOURCE: &str = "claude";
const CLAUDE_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "Stop",
    "StopFailure",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "SessionEnd",
];

pub struct ClaudeAdapter;

impl ClaudeAdapter {
    fn config_path() -> Option<PathBuf> {
        let home = std::env::var_os("USERPROFILE")?;
        Some(PathBuf::from(&home).join(".claude").join("settings.json"))
    }

    fn read_json_config(path: &PathBuf) -> Result<Value, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read config: {e}"))?;
        serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("parse config json: {e}"))
    }

    fn write_json_config(path: &PathBuf, value: &Value) -> Result<(), String> {
        let raw =
            serde_json::to_string_pretty(value).map_err(|e| format!("serialize config: {e}"))?;
        fs::write(path, raw).map_err(|e| format!("write config: {e}"))
    }

    fn install_into_value(value: Value) -> Value {
        templates::merge_managed_lifecycle_hooks(value, SOURCE, CLAUDE_EVENTS)
    }

    fn remove_from_value(value: &mut Value) -> usize {
        templates::remove_managed_lifecycle_hooks(value, SOURCE)
    }

    fn count_in_value(value: &Value) -> usize {
        templates::count_managed_lifecycle_hooks(value, SOURCE)
    }

    fn current_in_value(value: &Value) -> bool {
        templates::lifecycle_hooks_current(value, SOURCE, CLAUDE_EVENTS)
    }
}

impl AgentAdapter for ClaudeAdapter {
    fn source(&self) -> AgentSource {
        AgentSource::Claude
    }

    fn detect_config_path(&self) -> Option<PathBuf> {
        Self::config_path().filter(|p| p.exists())
    }

    fn verify(&self) -> HookHealth {
        let config_path = self.detect_config_path();
        let (managed_present, hooks_current) = config_path.as_ref().map_or((false, false), |p| {
            Self::read_json_config(p)
                .map(|config| {
                    (
                        Self::count_in_value(&config) > 0,
                        Self::current_in_value(&config),
                    )
                })
                .unwrap_or((false, false))
        });
        let runtime_health = runtime::hook_runtime_health(AgentSource::Claude);
        let installed = hooks_current && runtime_health.ready;
        let needs_repair = managed_present && !hooks_current;
        HookHealth {
            source: AgentSource::Claude,
            installed,
            needs_repair,
            config_path,
            message: if hooks_current && runtime_health.ready {
                "Claude Code hooks installed".to_string()
            } else if hooks_current {
                format!("Claude Code hooks installed but {}", runtime_health.message)
            } else if managed_present {
                "Claude Code hooks are outdated; click Repair to refresh".to_string()
            } else {
                "Claude Code hooks not installed".to_string()
            },
        }
    }
}

impl HookInstaller for ClaudeAdapter {
    fn install(&self) -> InstallResult {
        if let Err(e) = runtime::ensure_hook_runtime(AgentSource::Claude) {
            return InstallResult::Error(e);
        }

        let config_path = match Self::config_path() {
            Some(p) if p.exists() => p,
            Some(_) => return InstallResult::Error("Claude settings.json not found".to_string()),
            None => return InstallResult::Error("USERPROFILE not set".to_string()),
        };

        let config = match Self::read_json_config(&config_path) {
            Ok(config) => config,
            Err(e) => return InstallResult::Error(e),
        };

        if Self::current_in_value(&config) {
            return InstallResult::AlreadyInstalled;
        }

        let backup = install::create_backup(&config_path);
        let merged = Self::install_into_value(config);
        let hook_count = Self::count_in_value(&merged);
        match Self::write_json_config(&config_path, &merged) {
            Ok(()) => InstallResult::Installed { hook_count, backup },
            Err(e) => InstallResult::Error(e),
        }
    }

    fn uninstall(&self) -> InstallResult {
        let config_path = match Self::config_path() {
            Some(p) if p.exists() => p,
            Some(_) => return InstallResult::Error("Claude settings.json not found".to_string()),
            None => return InstallResult::Error("USERPROFILE not set".to_string()),
        };

        let mut config = match Self::read_json_config(&config_path) {
            Ok(config) => config,
            Err(e) => return InstallResult::Error(e),
        };
        let removed = Self::remove_from_value(&mut config);
        match Self::write_json_config(&config_path, &config) {
            Ok(()) => InstallResult::Uninstalled { removed },
            Err(e) => InstallResult::Error(e),
        }
    }

    fn verify_hooks(&self) -> bool {
        Self::config_path()
            .and_then(|p| Self::read_json_config(&p).ok())
            .map(|config| Self::current_in_value(&config))
            .unwrap_or(false)
            && runtime::hook_runtime_health(AgentSource::Claude).ready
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
    fn claude_install_uses_current_nested_hook_schema() {
        let config = json!({"hooks": {}});
        let merged = ClaudeAdapter::install_into_value(config);
        let session_start = merged["hooks"]["SessionStart"].as_array().unwrap();
        let command = session_start[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(command.contains("agent-island-bridge.exe"));
        assert!(command.contains(" --source claude --event SessionStart"));
        assert_eq!(session_start[0]["hooks"][0]["type"], "command");
    }

    #[test]
    fn claude_tool_and_permission_hooks_include_wildcard_matcher() {
        let config = json!({"hooks": {}});
        let merged = ClaudeAdapter::install_into_value(config);
        let pre_tool = merged["hooks"]["PreToolUse"].as_array().unwrap();
        let permission_request = merged["hooks"]["PermissionRequest"].as_array().unwrap();
        let post_tool = merged["hooks"]["PostToolUse"].as_array().unwrap();

        assert_eq!(pre_tool[0]["matcher"].as_str(), Some("*"));
        assert_eq!(permission_request[0]["matcher"].as_str(), Some("*"));
        assert_eq!(post_tool[0]["matcher"].as_str(), Some("*"));
    }

    #[test]
    fn claude_hooks_without_tool_matcher_are_outdated() {
        let command = templates::bridge_hook_command(SOURCE, "PreToolUse");
        let config = json!({"hooks": {
            "PreToolUse": [
                {"hooks": [{"type": "command", "command": command}]}
            ]
        }});

        assert!(!templates::lifecycle_hooks_current(
            &config,
            SOURCE,
            &["PreToolUse"]
        ));
    }

    #[test]
    fn claude_permission_request_without_matcher_is_outdated() {
        let command = templates::bridge_hook_command(SOURCE, "PermissionRequest");
        let config = json!({"hooks": {
            "PermissionRequest": [
                {"hooks": [{"type": "command", "command": command}]}
            ]
        }});

        assert!(!templates::lifecycle_hooks_current(
            &config,
            SOURCE,
            &["PermissionRequest"]
        ));
    }

    #[test]
    fn claude_install_creates_backup() {
        let dir = TempDir::new().unwrap();
        let claude_dir = dir.path().join(".claude");
        fs::create_dir_all(&claude_dir).unwrap();
        let config_path = claude_dir.join("settings.json");
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&json!({"hooks": {
                "SessionStart": [
                    {"hooks": [{"type": "command", "command": "echo user"}]}
                ]
            }}))
            .unwrap(),
        )
        .unwrap();

        let config = ClaudeAdapter::read_json_config(&config_path).unwrap();
        let merged = ClaudeAdapter::install_into_value(config);
        ClaudeAdapter::write_json_config(&config_path, &merged).unwrap();
        assert_eq!(ClaudeAdapter::count_in_value(&merged), CLAUDE_EVENTS.len());

        let raw = fs::read_to_string(&config_path).unwrap();
        assert!(raw.contains("echo user"));
        assert!(raw.contains("agent-island-bridge.exe"));
        assert!(raw.contains(" --source claude "));
    }

    #[test]
    fn claude_reads_bom_prefixed_json_config() {
        let dir = TempDir::new().unwrap();
        let config_path = dir.path().join("settings.json");
        fs::write(&config_path, "\u{feff}{\"hooks\":{}}").unwrap();

        let config = ClaudeAdapter::read_json_config(&config_path).unwrap();

        assert!(config.get("hooks").is_some());
    }

    #[test]
    fn claude_uninstall_preserves_user_hooks() {
        let dir = TempDir::new().unwrap();
        let claude_dir = dir.path().join(".claude");
        fs::create_dir_all(&claude_dir).unwrap();
        let config_path = claude_dir.join("settings.json");
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&json!({"hooks": {
                "SessionStart": [
                    {"hooks": [{"type": "command", "command": "echo user"}]},
                    {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand abc # agent-island-hook.cmd claude SessionStart"}]}
                ],
                "Stop": [
                    {"hooks": [{"type": "command", "command": "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand abc # agent-island-hook.cmd claude Stop"}]}
                ]
            }}))
            .unwrap(),
        )
        .unwrap();

        let mut config = ClaudeAdapter::read_json_config(&config_path).unwrap();
        let removed = ClaudeAdapter::remove_from_value(&mut config);
        ClaudeAdapter::write_json_config(&config_path, &config).unwrap();
        assert_eq!(removed, 2);

        let raw = fs::read_to_string(&config_path).unwrap();
        assert!(raw.contains("echo user"));
        assert!(!raw.contains("agent-island-hook.cmd"));
        assert!(!raw.contains("agent-island-bridge.exe"));
    }
}
