use crate::agents::{
    claude::ClaudeAdapter, codex::CodexAdapter, kimi::KimiAdapter, HookInstaller, InstallResult,
};
use crate::hooks::runtime;
use serde::Serialize;
use std::path::Path;

const RUNTIME_FILES: &[&str] = &["agent-island-bridge.exe", "agent-island-hook.cmd"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreSummary {
    pub claude_hooks_removed: usize,
    pub codex_hooks_removed: usize,
    pub kimi_entries_removed: usize,
    pub kimi_takeover_removed: usize,
    pub runtime_files_removed: usize,
    pub settings_updated: bool,
    pub errors: Vec<String>,
}

impl RestoreSummary {
    pub fn total_removed(&self) -> usize {
        self.claude_hooks_removed
            + self.codex_hooks_removed
            + self.kimi_entries_removed
            + self.kimi_takeover_removed
            + self.runtime_files_removed
    }

    pub fn message(&self) -> String {
        let mut parts = vec![format!(
            "Restore completed: removed {} Agent Island-managed item(s).",
            self.total_removed()
        )];
        if self.kimi_takeover_removed > 0 {
            parts.push("Legacy Kimi takeover files removed.".to_string());
        }
        if !self.errors.is_empty() {
            parts.push(format!("{} warning(s): {}", self.errors.len(), self.errors.join("; ")));
        }
        parts.join(" ")
    }
}

pub fn restore_agent_island_integrations() -> RestoreSummary {
    let mut summary = RestoreSummary {
        claude_hooks_removed: 0,
        codex_hooks_removed: 0,
        kimi_entries_removed: 0,
        kimi_takeover_removed: 0,
        runtime_files_removed: 0,
        settings_updated: false,
        errors: Vec::new(),
    };

    summary.kimi_takeover_removed = KimiAdapter::disable_approval_takeover();
    match uninstall_removed(ClaudeAdapter.uninstall()) {
        Ok(removed) => summary.claude_hooks_removed = removed,
        Err(error) => summary.errors.push(format!("Claude restore failed: {error}")),
    }
    match uninstall_removed(CodexAdapter.uninstall()) {
        Ok(removed) => summary.codex_hooks_removed = removed,
        Err(error) => summary.errors.push(format!("Codex restore failed: {error}")),
    }
    match uninstall_removed(KimiAdapter.uninstall()) {
        Ok(removed) => summary.kimi_entries_removed = removed,
        Err(error) => summary.errors.push(format!("Kimi restore failed: {error}")),
    }
    match remove_hook_runtime_in_dir(&runtime::runtime_bin_dir()) {
        Ok(removed) => summary.runtime_files_removed = removed,
        Err(error) => summary
            .errors
            .push(format!("Runtime cleanup failed: {error}")),
    }

    summary
}

pub fn remove_hook_runtime_in_dir(runtime_dir: &Path) -> Result<usize, String> {
    let mut removed = 0;
    for name in RUNTIME_FILES {
        let path = runtime_dir.join(name);
        if !path.exists() {
            continue;
        }
        std::fs::remove_file(&path)
            .map_err(|error| format!("remove {}: {error}", path.display()))?;
        removed += 1;
    }
    Ok(removed)
}

fn uninstall_removed(result: InstallResult) -> Result<usize, String> {
    match result {
        InstallResult::Uninstalled { removed } => Ok(removed),
        InstallResult::AlreadyInstalled => Ok(0),
        InstallResult::Installed { .. } | InstallResult::Repaired { .. } => Ok(0),
        InstallResult::Error(message) => Err(message),
    }
}
