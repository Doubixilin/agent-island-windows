use crate::events::AgentSource;
use std::path::{Path, PathBuf};

const HOOK_WRAPPER: &str = r#"@echo off
REM Agent Island hook wrapper
setlocal enabledelayedexpansion
set "SOURCE=%~1"
set "EVENT=%~2"
set "BRIDGE=%LOCALAPPDATA%\AgentIsland\bin\agent-island-bridge.exe"
set "LOGFILE=%TEMP%\agent-island-events.log"
set "TMPIN=%TEMP%\agent-island-hook-%RANDOM%-%RANDOM%.json"

more > "%TMPIN%"
for %%A in ("%TMPIN%") do if %%~zA==0 echo {} > "%TMPIN%"

"%BRIDGE%" --source "%SOURCE%" --event "%EVENT%" < "%TMPIN%" > "%TMPIN%.out" 2> "%TMPIN%.err"
set "EXITCODE=%ERRORLEVEL%"

type "%TMPIN%.out"
type "%TMPIN%.out" >> "%LOGFILE%"
type "%TMPIN%.err" >> "%LOGFILE%"
echo [%DATE% %TIME%] hook: source=%SOURCE% event=%EVENT% exit=%EXITCODE% >> "%LOGFILE%"

del "%TMPIN%" >nul 2>nul
del "%TMPIN%.out" >nul 2>nul
del "%TMPIN%.err" >nul 2>nul
exit /b %EXITCODE%
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeHealth {
    pub ready: bool,
    pub message: String,
}

pub fn runtime_bin_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AgentIsland")
        .join("bin")
}

pub fn hook_runtime_health(source: AgentSource) -> RuntimeHealth {
    hook_runtime_health_in_dir(source, &runtime_bin_dir())
}

pub fn hook_runtime_health_in_dir(_source: AgentSource, bin_dir: &Path) -> RuntimeHealth {
    let bridge = bin_dir.join("agent-island-bridge.exe");
    let wrapper = bin_dir.join("agent-island-hook.cmd");
    let mut missing = Vec::new();

    if !is_file(&bridge) {
        missing.push(bridge.display().to_string());
    }
    if !is_file(&wrapper) {
        missing.push(wrapper.display().to_string());
    }

    if missing.is_empty() {
        RuntimeHealth {
            ready: true,
            message: "Agent Island runtime available".to_string(),
        }
    } else {
        RuntimeHealth {
            ready: false,
            message: format!("Agent Island runtime missing: {}", missing.join(", ")),
        }
    }
}

pub fn ensure_hook_runtime(source: AgentSource) -> Result<(), String> {
    ensure_hook_runtime_in_dir(source, &runtime_bin_dir())
}

pub fn ensure_hook_runtime_in_dir(source: AgentSource, bin_dir: &Path) -> Result<(), String> {
    ensure_hook_wrapper_in_dir(bin_dir)
        .map_err(|e| format!("write Agent Island hook wrapper: {e}"))?;
    let deployed_bridge = bin_dir.join("agent-island-bridge.exe");
    if let Some(bridge) = bridge_candidate_paths()
        .into_iter()
        .find(|path| path.is_file())
    {
        copy_bridge_to_dir(bin_dir, &bridge)
            .map_err(|e| format!("deploy Agent Island bridge: {e}"))?;
    } else if !deployed_bridge.is_file() {
        return Err("Agent Island bridge binary not found in app bundle or dev target".to_string());
    }
    let health = hook_runtime_health_in_dir(source, bin_dir);
    if health.ready {
        Ok(())
    } else {
        Err(health.message)
    }
}

fn ensure_hook_wrapper_in_dir(bin_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(&bin_dir)?;
    let wrapper = bin_dir.join("agent-island-hook.cmd");
    if std::fs::read_to_string(&wrapper).ok().as_deref() != Some(HOOK_WRAPPER) {
        std::fs::write(wrapper, HOOK_WRAPPER)?;
    }
    Ok(())
}

pub fn ensure_hook_runtime_in_dir_from_source(
    source: AgentSource,
    bin_dir: &Path,
    bridge_source: &Path,
) -> Result<(), String> {
    ensure_hook_wrapper_in_dir(bin_dir)
        .map_err(|e| format!("write Agent Island hook wrapper: {e}"))?;
    copy_bridge_to_dir(bin_dir, bridge_source)
        .map_err(|e| format!("deploy Agent Island bridge: {e}"))?;
    let health = hook_runtime_health_in_dir(source, bin_dir);
    if health.ready {
        Ok(())
    } else {
        Err(health.message)
    }
}

fn copy_bridge_to_dir(bin_dir: &Path, bridge_source: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(bin_dir)?;
    std::fs::copy(bridge_source, bin_dir.join("agent-island-bridge.exe"))?;
    Ok(())
}

fn bridge_candidate_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("AGENT_ISLAND_BRIDGE_EXE") {
        candidates.push(PathBuf::from(path));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("agent-island-bridge.exe"));
            candidates.push(dir.join("agent-island-bridge-x86_64-pc-windows-msvc.exe"));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("tools")
            .join("agent-island-bridge")
            .join("target")
            .join("debug")
            .join("agent-island-bridge.exe"),
    );
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("binaries")
            .join("agent-island-bridge-x86_64-pc-windows-msvc.exe"),
    );
    candidates
}

fn is_file(path: &Path) -> bool {
    path.metadata()
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_and_codex_require_bridge_and_wrapper() {
        let dir = tempfile::tempdir().unwrap();

        let missing = hook_runtime_health_in_dir(AgentSource::Claude, dir.path());
        assert!(!missing.ready);
        assert!(missing.message.contains("agent-island-bridge.exe"));
        assert!(missing.message.contains("agent-island-hook.cmd"));

        std::fs::write(dir.path().join("agent-island-bridge.exe"), "bridge").unwrap();
        assert!(!hook_runtime_health_in_dir(AgentSource::Claude, dir.path()).ready);
        std::fs::write(dir.path().join("agent-island-hook.cmd"), "wrapper").unwrap();
        assert!(hook_runtime_health_in_dir(AgentSource::Claude, dir.path()).ready);
        assert!(hook_runtime_health_in_dir(AgentSource::Codex, dir.path()).ready);
    }

    #[test]
    fn kimi_requires_bridge_and_wrapper() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("agent-island-bridge.exe"), "bridge").unwrap();

        let missing = hook_runtime_health_in_dir(AgentSource::Kimi, dir.path());
        assert!(!missing.ready);
        assert!(missing.message.contains("agent-island-hook.cmd"));

        std::fs::write(dir.path().join("agent-island-hook.cmd"), "wrapper").unwrap();
        assert!(hook_runtime_health_in_dir(AgentSource::Kimi, dir.path()).ready);
    }

    #[test]
    fn ensure_runtime_copies_bridge_from_source() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source-bridge.exe");
        let bin_dir = dir.path().join("bin");
        std::fs::write(&source, "bridge-v1").unwrap();

        ensure_hook_runtime_in_dir_from_source(AgentSource::Claude, &bin_dir, &source).unwrap();

        assert_eq!(
            std::fs::read_to_string(bin_dir.join("agent-island-bridge.exe")).unwrap(),
            "bridge-v1"
        );
        assert!(hook_runtime_health_in_dir(AgentSource::Claude, &bin_dir).ready);
    }

    #[test]
    fn ensure_runtime_refreshes_existing_bridge_from_source() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source-bridge.exe");
        let bin_dir = dir.path().join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::write(&source, "bridge-v2").unwrap();
        std::fs::write(bin_dir.join("agent-island-bridge.exe"), "bridge-v1").unwrap();

        ensure_hook_runtime_in_dir_from_source(AgentSource::Claude, &bin_dir, &source).unwrap();

        assert_eq!(
            std::fs::read_to_string(bin_dir.join("agent-island-bridge.exe")).unwrap(),
            "bridge-v2"
        );
    }
}
