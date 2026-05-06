use crate::agents::HookHealth;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DiagnosticSources {
    pub bridge_log: PathBuf,
    pub transcript_log: PathBuf,
    pub response_dir: PathBuf,
    pub bridge_binary: PathBuf,
}

#[derive(Debug, Serialize)]
struct DiagnosticBundle<'a> {
    generated_at_ms: i64,
    hook_health: &'a [HookHealth],
    paths: BTreeMap<String, String>,
    logs: BTreeMap<String, Vec<String>>,
}

pub fn default_sources() -> DiagnosticSources {
    let temp = std::env::temp_dir();
    let local_appdata = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let agent_dir = local_appdata.join("AgentIsland");
    DiagnosticSources {
        bridge_log: temp.join("agent-island-events.log"),
        transcript_log: temp.join("agent-island-transcript.log"),
        response_dir: agent_dir.join("responses"),
        bridge_binary: agent_dir.join("bin").join("agent-island-bridge.exe"),
    }
}

pub fn export_diagnostics_to_dir(
    output_dir: &Path,
    hook_health: &[HookHealth],
    sources: &DiagnosticSources,
) -> Result<PathBuf, String> {
    fs::create_dir_all(output_dir).map_err(|e| format!("create diagnostics dir: {e}"))?;

    let mut paths = BTreeMap::new();
    paths.insert(
        "bridge_log".to_string(),
        sources.bridge_log.display().to_string(),
    );
    paths.insert(
        "transcript_log".to_string(),
        sources.transcript_log.display().to_string(),
    );
    paths.insert(
        "response_dir".to_string(),
        sources.response_dir.display().to_string(),
    );
    paths.insert(
        "bridge_binary".to_string(),
        sources.bridge_binary.display().to_string(),
    );

    let mut logs = BTreeMap::new();
    logs.insert("bridge".to_string(), tail_lines(&sources.bridge_log, 80));
    logs.insert(
        "transcript".to_string(),
        tail_lines(&sources.transcript_log, 80),
    );

    let bundle = DiagnosticBundle {
        generated_at_ms: now_ms(),
        hook_health,
        paths,
        logs,
    };

    let path = output_dir.join(format!(
        "agent-island-diagnostics-{}.json",
        bundle.generated_at_ms
    ));
    let raw =
        serde_json::to_string_pretty(&bundle).map_err(|e| format!("serialize diagnostics: {e}"))?;
    fs::write(&path, raw).map_err(|e| format!("write diagnostics: {e}"))?;
    Ok(path)
}

pub fn default_output_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AgentIsland")
        .join("diagnostics")
}

fn tail_lines(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut lines: Vec<String> = raw.lines().map(str::to_string).collect();
    if lines.len() > max_lines {
        lines.drain(0..lines.len() - max_lines);
    }
    lines
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::AgentSource;

    #[test]
    fn export_includes_hook_health_and_log_tails() {
        let dir = tempfile::TempDir::new().unwrap();
        let bridge_log = dir.path().join("bridge.log");
        let transcript_log = dir.path().join("transcript.log");
        fs::write(&bridge_log, "bridge one\nbridge two\n").unwrap();
        fs::write(&transcript_log, "transcript one\ntranscript two\n").unwrap();

        let sources = DiagnosticSources {
            bridge_log,
            transcript_log,
            response_dir: dir.path().join("responses"),
            bridge_binary: dir.path().join("agent-island-bridge.exe"),
        };
        let health = vec![HookHealth {
            source: AgentSource::Codex,
            installed: true,
            needs_repair: false,
            config_path: Some(PathBuf::from("C:\\Users\\me\\.codex\\hooks.json")),
            message: "Codex hooks installed".to_string(),
        }];

        let path = export_diagnostics_to_dir(dir.path(), &health, &sources).unwrap();
        let raw = fs::read_to_string(path).unwrap();

        assert!(raw.contains("Codex hooks installed"));
        assert!(raw.contains("bridge two"));
        assert!(raw.contains("transcript two"));
    }
}
