use crate::events::{AgentEvent, AgentEventKind, AgentSource, TerminalRef};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ProcessInfo {
    pub process_id: u32,
    pub name: String,
    #[serde(default)]
    pub command_line: Option<String>,
}

pub fn running_agent_sources() -> Vec<AgentSource> {
    match read_agent_processes() {
        Ok(processes) => classify_running_sources(&processes),
        Err(err) => {
            eprintln!("agent-island process scan failed: {err}");
            Vec::new()
        }
    }
}

pub fn process_session_event(
    source: AgentSource,
    event: AgentEventKind,
    timestamp_ms: i64,
) -> AgentEvent {
    AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: source.clone(),
        event,
        session_id: format!("process:{}", source_slug(&source)),
        request_id: None,
        cwd: None,
        timestamp_ms,
        terminal: Some(TerminalRef {
            pid: None,
            window_title: Some("Detected running process".to_string()),
            pane_id: None,
        }),
        payload: json!({
            "synthetic": true,
            "detector": "process_scan",
        }),
    }
}

fn read_agent_processes() -> Result<Vec<ProcessInfo>, String> {
    read_agent_processes_platform()
}

#[cfg(target_os = "windows")]
fn read_agent_processes_platform() -> Result<Vec<ProcessInfo>, String> {
    if let Ok(processes) = read_agent_processes_from_wmi() {
        return Ok(processes);
    }

    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err("CreateToolhelp32Snapshot failed".to_string());
        }

        let mut processes = Vec::new();
        let mut entry = std::mem::zeroed::<PROCESSENTRY32W>();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let name = wide_process_name(&entry.szExeFile);
                let lower = name.to_ascii_lowercase();
                if matches!(lower.as_str(), "claude.exe" | "kimi.exe" | "codex.exe") {
                    processes.push(ProcessInfo {
                        process_id: entry.th32ProcessID,
                        name,
                        command_line: None,
                    });
                }

                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snapshot);
        Ok(processes)
    }
}

#[cfg(target_os = "windows")]
fn read_agent_processes_from_wmi() -> Result<Vec<ProcessInfo>, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = r#"
$names = @('claude.exe','kimi.exe','codex.exe','node.exe','powershell.exe','pwsh.exe','cmd.exe')
Get-CimInstance Win32_Process |
  Where-Object { $names -contains $_.Name.ToLowerInvariant() } |
  Select-Object ProcessId,Name,CommandLine |
  ConvertTo-Json -Compress
"#;
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("query process command lines: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| format!("parse process json: {e}"))?;
    let values = match value {
        serde_json::Value::Array(values) => values,
        serde_json::Value::Object(_) => vec![value],
        _ => Vec::new(),
    };

    let mut processes = Vec::new();
    for value in values {
        let process = ProcessInfo {
            process_id: value
                .get("ProcessId")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or_default() as u32,
            name: value
                .get("Name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string(),
            command_line: value
                .get("CommandLine")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
        };
        if classify_process(&process).is_some() {
            processes.push(process);
        }
    }
    Ok(processes)
}

#[cfg(not(target_os = "windows"))]
fn read_agent_processes_platform() -> Result<Vec<ProcessInfo>, String> {
    Ok(Vec::new())
}

pub fn classify_running_sources(processes: &[ProcessInfo]) -> Vec<AgentSource> {
    let mut sources = HashSet::new();
    for process in processes {
        if let Some(source) = classify_process(process) {
            sources.insert(source);
        }
    }

    let order = [AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi];
    order
        .into_iter()
        .filter(|source| sources.contains(source))
        .collect()
}

fn classify_process(process: &ProcessInfo) -> Option<AgentSource> {
    let name = process.name.to_ascii_lowercase();
    let command_line = process
        .command_line
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();

    match name.as_str() {
        "claude.exe" => Some(AgentSource::Claude),
        "kimi.exe" => Some(AgentSource::Kimi),
        "codex.exe" => Some(AgentSource::Codex),
        "node.exe" | "powershell.exe" | "pwsh.exe" | "cmd.exe" => {
            classify_agent_command_line(&command_line)
        }
        _ => classify_agent_command_line(&command_line),
    }
}

fn classify_agent_command_line(command_line: &str) -> Option<AgentSource> {
    if command_line.contains("claude-code") || command_line.contains("claude.ps1") {
        Some(AgentSource::Claude)
    } else if command_line.contains("codex.ps1")
        || command_line.contains("\\codex.cmd")
        || command_line.contains("/codex.cmd")
        || command_line.contains("@openai/codex")
    {
        Some(AgentSource::Codex)
    } else if command_line.contains("\\kimi.exe")
        || command_line.contains("/kimi.exe")
        || command_line.contains("kimi.ps1")
        || command_line.contains("kimi-code")
    {
        Some(AgentSource::Kimi)
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn wide_process_name(buffer: &[u16]) -> String {
    let len = buffer
        .iter()
        .position(|ch| *ch == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}

fn source_slug(source: &AgentSource) -> &'static str {
    match source {
        AgentSource::Codex => "codex",
        AgentSource::Claude => "claude",
        AgentSource::Kimi => "kimi",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(name: &str) -> ProcessInfo {
        ProcessInfo {
            process_id: 1,
            name: name.to_string(),
            command_line: None,
        }
    }

    fn process_with_command(name: &str, command_line: &str) -> ProcessInfo {
        ProcessInfo {
            process_id: 1,
            name: name.to_string(),
            command_line: Some(command_line.to_string()),
        }
    }

    #[test]
    fn classify_detects_one_source_per_agent() {
        let sources = classify_running_sources(&[
            process("claude.exe"),
            process("kimi.exe"),
            process("codex.exe"),
            process("Codex.exe"),
        ]);

        assert_eq!(
            sources,
            vec![AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi]
        );
    }

    #[test]
    fn classify_ignores_unrelated_processes() {
        let sources = classify_running_sources(&[process("node.exe"), process("powershell.exe")]);

        assert!(sources.is_empty());
    }

    #[test]
    fn classify_detects_agent_shims_from_command_line() {
        let sources = classify_running_sources(&[
            process_with_command(
                "node.exe",
                r#"node C:\Users\me\AppData\Roaming\npm\node_modules\@anthropic-ai\claude-code\cli.js"#,
            ),
            process_with_command(
                "powershell.exe",
                r#"powershell -File C:\Users\me\AppData\Roaming\npm\codex.ps1"#,
            ),
            process_with_command("cmd.exe", r#"cmd /c C:\Users\me\.local\bin\kimi.exe"#),
        ]);

        assert_eq!(
            sources,
            vec![AgentSource::Codex, AgentSource::Claude, AgentSource::Kimi]
        );
    }
}
