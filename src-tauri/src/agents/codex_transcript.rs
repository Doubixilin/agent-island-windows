use crate::events::{AgentEvent, AgentEventKind, AgentSource};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub fn codex_sessions_root() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")?;
    Some(PathBuf::from(home).join(".codex").join("sessions"))
}

pub fn discover_recent_session_files(root: &Path, limit: usize) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_jsonl_files(root, &mut files);
    files.sort_by_key(|path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    files.reverse();
    files.truncate(limit);
    files
}

pub fn events_from_file(path: &Path) -> Result<Vec<AgentEvent>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("read transcript: {e}"))?;
    Ok(raw.lines().filter_map(event_from_jsonl_line).collect())
}

pub struct CodexTranscriptWatcher {
    offsets: BTreeMap<PathBuf, u64>,
    session_ids: BTreeMap<PathBuf, String>,
}

impl CodexTranscriptWatcher {
    pub fn new() -> Self {
        Self {
            offsets: BTreeMap::new(),
            session_ids: BTreeMap::new(),
        }
    }

    pub fn seed_root(&mut self, root: &Path, limit: usize) {
        for path in discover_recent_session_files(root, limit) {
            self.seed_file(&path);
        }
    }

    fn seed_file(&mut self, path: &Path) {
        if let Ok(raw) = fs::read_to_string(path) {
            for line in raw.lines() {
                if let Some(event) = event_from_jsonl_line(line) {
                    if event.event == AgentEventKind::SessionStart {
                        self.session_ids
                            .insert(path.to_path_buf(), event.session_id);
                    }
                }
            }
        }
        if let Ok(metadata) = fs::metadata(path) {
            self.offsets.insert(path.to_path_buf(), metadata.len());
        }
    }

    pub fn poll_root(&mut self, root: &Path, limit: usize) -> Vec<AgentEvent> {
        discover_recent_session_files(root, limit)
            .into_iter()
            .flat_map(|path| self.poll_file(&path).unwrap_or_default())
            .collect()
    }

    pub fn poll_file(&mut self, path: &Path) -> Result<Vec<AgentEvent>, String> {
        let mut file = fs::File::open(path).map_err(|e| format!("open transcript: {e}"))?;
        let offset = self.offsets.get(path).copied().unwrap_or(0);
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("seek transcript: {e}"))?;

        let mut raw = String::new();
        file.read_to_string(&mut raw)
            .map_err(|e| format!("read transcript: {e}"))?;
        let new_offset = file
            .stream_position()
            .map_err(|e| format!("read transcript offset: {e}"))?;
        self.offsets.insert(path.to_path_buf(), new_offset);

        let mut events = Vec::new();
        for line in raw.lines() {
            let Some(mut event) = event_from_jsonl_line(line) else {
                continue;
            };
            if event.event == AgentEventKind::SessionStart {
                self.session_ids
                    .insert(path.to_path_buf(), event.session_id.clone());
            } else if matches!(
                event.event,
                AgentEventKind::Stop
                    | AgentEventKind::PermissionRequest
                    | AgentEventKind::PostToolUse
                    | AgentEventKind::PostToolUseFailure
            ) {
                if let Some(session_id) = self.session_ids.get(path) {
                    event.session_id = session_id.clone();
                }
            }
            events.push(event);
        }

        Ok(events)
    }
}

pub fn event_from_jsonl_line(line: &str) -> Option<AgentEvent> {
    let value: Value = serde_json::from_str(line.trim_start_matches('\u{feff}')).ok()?;
    match value.get("type").and_then(Value::as_str)? {
        "session_meta" => session_start_from_meta(&value),
        "event_msg" => codex_desktop_approval_from_event_msg(&value)
            .or_else(|| codex_guardian_assessment_from_event_msg(&value))
            .or_else(|| codex_cli_shell_permission_resolution_from_event_msg(&value))
            .or_else(|| stop_from_task_complete(&value)),
        "response_item" => codex_cli_shell_permission_from_response_item(&value)
            .or_else(|| codex_cli_shell_permission_resolution_from_response_item(&value)),
        _ => None,
    }
}

fn collect_jsonl_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl_files(&path, files);
        } else if path.extension().and_then(|s| s.to_str()) == Some("jsonl") {
            files.push(path);
        }
    }
}

fn session_start_from_meta(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    let session_id = payload.get("id").and_then(Value::as_str)?.to_string();
    let cwd = payload
        .get("cwd")
        .and_then(Value::as_str)
        .map(str::to_string);
    Some(AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event: AgentEventKind::SessionStart,
        session_id,
        request_id: None,
        cwd,
        timestamp_ms: timestamp_ms(value),
        terminal: None,
        payload: json!({ "raw": payload }),
    })
}

fn stop_from_task_complete(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    if payload.get("type").and_then(Value::as_str)? != "task_complete" {
        return None;
    }

    let session_id = payload
        .get("turn_id")
        .and_then(Value::as_str)
        .or_else(|| payload.get("session_id").and_then(Value::as_str))
        .unwrap_or("unknown-session")
        .to_string();

    Some(AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event: AgentEventKind::Stop,
        session_id,
        request_id: None,
        cwd: None,
        timestamp_ms: timestamp_ms(value),
        terminal: None,
        payload: json!({ "raw": payload }),
    })
}

fn codex_desktop_approval_from_event_msg(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    if payload.get("type").and_then(Value::as_str)? != "user_message" {
        return None;
    }
    let message = payload.get("message").and_then(Value::as_str)?;
    let planned_action = extract_codex_planned_action(message)?;
    let server = planned_action
        .get("server")
        .and_then(Value::as_str)
        .unwrap_or("codex");
    let tool_name = planned_action
        .get("tool_name")
        .and_then(Value::as_str)
        .or_else(|| planned_action.get("tool").and_then(Value::as_str))
        .unwrap_or("tool");
    let title = planned_action
        .get("arguments")
        .and_then(|args| args.get("title"))
        .and_then(Value::as_str)
        .unwrap_or(tool_name);
    let session_id = extract_reviewed_codex_session_id(message)
        .unwrap_or_else(|| format!("codex-desktop-{}", timestamp_ms(value)));
    let timestamp = timestamp_ms(value);
    let request_id = format!("codex-desktop:{session_id}:{timestamp}:{server}:{tool_name}");

    Some(AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event: AgentEventKind::PermissionRequest,
        session_id,
        request_id: Some(request_id),
        cwd: None,
        timestamp_ms: timestamp,
        terminal: None,
        payload: json!({
            "actionable": false,
            "approval_source": "codex_desktop_guardian",
            "title": title,
            "server": server,
            "tool_name": tool_name,
            "planned_action": planned_action,
            "message": "Codex Desktop approval detected. Approve or deny it in the Codex window."
        }),
    })
}

fn codex_guardian_assessment_from_event_msg(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    if payload.get("type").and_then(Value::as_str)? != "guardian_assessment" {
        return None;
    }

    let action = payload.get("action")?;
    if action.get("type").and_then(Value::as_str)? != "mcp_tool_call" {
        return None;
    }

    let status = payload.get("status").and_then(Value::as_str)?;
    let event = match status {
        "in_progress" => AgentEventKind::PermissionRequest,
        "approved" | "allowed" | "completed" => AgentEventKind::PostToolUse,
        "denied" | "rejected" | "failed" | "error" => AgentEventKind::PostToolUseFailure,
        _ => return None,
    };

    let server = action
        .get("server")
        .and_then(Value::as_str)
        .unwrap_or("codex");
    let tool_name = action
        .get("tool_name")
        .and_then(Value::as_str)
        .or_else(|| action.get("tool").and_then(Value::as_str))
        .unwrap_or("tool");
    let title = action
        .get("tool_title")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or(tool_name);
    let guardian_id = payload
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("guardian");
    let target_item_id = payload
        .get("target_item_id")
        .and_then(Value::as_str)
        .unwrap_or("target");
    let session_id = payload
        .get("turn_id")
        .and_then(Value::as_str)
        .unwrap_or(target_item_id)
        .to_string();
    let request_id = format!("codex-guardian:{guardian_id}:{target_item_id}");

    Some(AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event,
        session_id,
        request_id: Some(request_id),
        cwd: None,
        timestamp_ms: timestamp_ms(value),
        terminal: None,
        payload: json!({
            "actionable": false,
            "approval_source": "codex_desktop_guardian",
            "status": status,
            "title": title,
            "server": server,
            "tool_name": tool_name,
            "action": action,
            "message": "Codex Desktop approval detected. Approve or deny it in the Codex window."
        }),
    })
}

fn codex_cli_shell_permission_from_response_item(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    if payload.get("type").and_then(Value::as_str)? != "function_call" {
        return None;
    }
    if payload.get("name").and_then(Value::as_str)? != "shell_command" {
        return None;
    }
    let call_id = payload.get("call_id").and_then(Value::as_str)?;
    let arguments = parse_json_string_field(payload, "arguments")?;
    if arguments
        .get("sandbox_permissions")
        .and_then(Value::as_str)
        != Some("require_escalated")
    {
        return None;
    }
    let command = arguments
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or("shell command");
    let title = command_preview(command);
    Some(AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event: AgentEventKind::PermissionRequest,
        session_id: call_id.to_string(),
        request_id: Some(codex_cli_request_id(call_id)),
        cwd: arguments
            .get("workdir")
            .and_then(Value::as_str)
            .map(str::to_string),
        timestamp_ms: timestamp_ms(value),
        terminal: None,
        payload: json!({
            "actionable": false,
            "approval_source": "codex_cli_shell_permission",
            "title": title,
            "command": command,
            "message": "Codex CLI approval detected. Approve or deny it in the Codex terminal."
        }),
    })
}

fn codex_cli_shell_permission_resolution_from_event_msg(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    if payload.get("type").and_then(Value::as_str)? != "exec_command_end" {
        return None;
    }
    let call_id = payload.get("call_id").and_then(Value::as_str)?;
    Some(codex_cli_permission_resolution_event(value, call_id, payload.get("status")))
}

fn codex_cli_shell_permission_resolution_from_response_item(value: &Value) -> Option<AgentEvent> {
    let payload = value.get("payload")?;
    if payload.get("type").and_then(Value::as_str)? != "function_call_output" {
        return None;
    }
    let call_id = payload.get("call_id").and_then(Value::as_str)?;
    Some(codex_cli_permission_resolution_event(value, call_id, None))
}

fn codex_cli_permission_resolution_event(
    value: &Value,
    call_id: &str,
    status: Option<&Value>,
) -> AgentEvent {
    let failed = status.and_then(Value::as_str) == Some("failed");
    AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event: if failed {
            AgentEventKind::PostToolUseFailure
        } else {
            AgentEventKind::PostToolUse
        },
        session_id: call_id.to_string(),
        request_id: Some(codex_cli_request_id(call_id)),
        cwd: None,
        timestamp_ms: timestamp_ms(value),
        terminal: None,
        payload: json!({
            "approval_source": "codex_cli_shell_permission",
            "call_id": call_id
        }),
    }
}

fn parse_json_string_field(value: &Value, field: &str) -> Option<Value> {
    serde_json::from_str(value.get(field)?.as_str()?).ok()
}

fn codex_cli_request_id(call_id: &str) -> String {
    format!("codex-cli-shell:{call_id}")
}

fn command_preview(command: &str) -> String {
    const MAX_CHARS: usize = 96;
    let compact = command.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= MAX_CHARS {
        compact
    } else {
        format!(
            "{}...",
            compact.chars().take(MAX_CHARS.saturating_sub(3)).collect::<String>()
        )
    }
}

fn extract_reviewed_codex_session_id(message: &str) -> Option<String> {
    let marker = "Reviewed Codex session id:";
    let after = message.split_once(marker)?.1.trim_start();
    after
        .lines()
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn extract_codex_planned_action(message: &str) -> Option<Value> {
    let start_marker = ">>> APPROVAL REQUEST START";
    let end_marker = ">>> APPROVAL REQUEST END";
    let start = message.find(start_marker)?;
    let end = message[start..]
        .find(end_marker)
        .map(|offset| start + offset)?;
    let block = &message[start..end];
    let json_marker = "Planned action JSON:";
    let json_start = block.find(json_marker)? + json_marker.len();
    let json_text = extract_first_json_object(&block[json_start..])?;
    serde_json::from_str(json_text).ok()
}

fn extract_first_json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for index in start..bytes.len() {
        let ch = bytes[index] as char;
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&text[start..=index]);
                }
            }
            _ => {}
        }
    }
    None
}

fn timestamp_ms(value: &Value) -> i64 {
    value
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(parse_rfc3339_millis_utc)
        .unwrap_or(0)
}

fn parse_rfc3339_millis_utc(timestamp: &str) -> Option<i64> {
    let timestamp = timestamp.strip_suffix('Z')?;
    let (date, time) = timestamp.split_once('T')?;
    let mut date_parts = date.split('-');
    let year = date_parts.next()?.parse::<i32>().ok()?;
    let month = date_parts.next()?.parse::<u32>().ok()?;
    let day = date_parts.next()?.parse::<u32>().ok()?;

    let (hms, millis) = match time.split_once('.') {
        Some((hms, fraction)) => {
            let millis = fraction
                .chars()
                .take(3)
                .collect::<String>()
                .parse::<i64>()
                .unwrap_or(0);
            (hms, millis)
        }
        None => (time, 0),
    };

    let mut time_parts = hms.split(':');
    let hour = time_parts.next()?.parse::<i64>().ok()?;
    let minute = time_parts.next()?.parse::<i64>().ok()?;
    let second = time_parts.next()?.parse::<i64>().ok()?;

    let days = days_from_civil(year, month, day)?;
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000 + millis)
}

fn days_from_civil(year: i32, month: u32, day: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let year = year - i32::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month = month as i32;
    let day = day as i32;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_session_meta_as_session_start() {
        let line = r#"{"timestamp":"2026-05-05T02:52:11.496Z","type":"session_meta","payload":{"id":"019df60c-d1aa-7900-bb21-aba1e1b0ed90","cwd":"D:\\GIThub\\DEV\\18.island\\windows-agent-island","originator":"codex_exec","cli_version":"0.128.0"}}"#;
        let event = event_from_jsonl_line(line).expect("event");
        assert_eq!(event.source, AgentSource::Codex);
        assert_eq!(event.event, AgentEventKind::SessionStart);
        assert_eq!(event.session_id, "019df60c-d1aa-7900-bb21-aba1e1b0ed90");
        assert_eq!(event.timestamp_ms, 1777949531496);
    }

    #[test]
    fn parses_task_complete_as_stop() {
        let line = r#"{"timestamp":"2026-05-05T02:52:15.604Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"019df60c-d211-72f0-8d94-88b8b031b560","last_agent_message":"hook smoke ok"}}"#;
        let event = event_from_jsonl_line(line).expect("event");
        assert_eq!(event.source, AgentSource::Codex);
        assert_eq!(event.event, AgentEventKind::Stop);
        assert_eq!(event.session_id, "019df60c-d211-72f0-8d94-88b8b031b560");
        assert_eq!(event.timestamp_ms, 1777949535604);
    }

    #[test]
    fn ignores_unrelated_lines() {
        let line = r#"{"timestamp":"2026-05-05T02:52:15.356Z","type":"response_item","payload":{"type":"message"}}"#;
        assert!(event_from_jsonl_line(line).is_none());
    }

    #[test]
    fn parses_codex_desktop_guardian_approval_as_non_actionable_permission() {
        let line = r#"{"timestamp":"2026-05-06T01:40:12.123Z","type":"event_msg","payload":{"type":"user_message","message":"Reviewed Codex session id: 019dfb24-aaaa-bbbb-cccc-123456789abc\n\nThe Codex agent has requested the following action:\n>>> APPROVAL REQUEST START\nAssess the exact planned action below.\nPlanned action JSON:\n{\n  \"arguments\": {\n    \"title\": \"Inspect Tauri config text\",\n    \"code\": \"const cfg = { nested: { value: \\\"brace } inside string\\\" } };\"\n  },\n  \"server\": \"node_repl\",\n  \"tool\": \"mcp_tool_call\",\n  \"tool_name\": \"js\"\n}\n>>> APPROVAL REQUEST END\n"}}"#;

        let event = event_from_jsonl_line(line).expect("approval event");

        assert_eq!(event.source, AgentSource::Codex);
        assert_eq!(event.event, AgentEventKind::PermissionRequest);
        assert_eq!(event.session_id, "019dfb24-aaaa-bbbb-cccc-123456789abc");
        assert_eq!(
            event.payload.get("approval_source").and_then(Value::as_str),
            Some("codex_desktop_guardian")
        );
        assert_eq!(
            event.payload.get("actionable").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            event.payload.get("server").and_then(Value::as_str),
            Some("node_repl")
        );
        assert_eq!(
            event.payload.get("tool_name").and_then(Value::as_str),
            Some("js")
        );
        assert_eq!(
            event.payload.get("title").and_then(Value::as_str),
            Some("Inspect Tauri config text")
        );
    }

    #[test]
    fn parses_guardian_assessment_in_progress_as_external_approval() {
        let line = r#"{"timestamp":"2026-05-06T03:20:10.000Z","type":"event_msg","payload":{"type":"guardian_assessment","id":"g1","target_item_id":"call_123","turn_id":"turn_abc","status":"in_progress","action":{"type":"mcp_tool_call","server":"node_repl","tool_name":"js","tool_title":"Run Node REPL"}}}"#;
        let event = event_from_jsonl_line(line).expect("guardian event");

        assert_eq!(event.source, AgentSource::Codex);
        assert_eq!(event.event, AgentEventKind::PermissionRequest);
        assert_eq!(event.session_id, "turn_abc");
        assert_eq!(
            event.request_id.as_deref(),
            Some("codex-guardian:g1:call_123")
        );
        assert_eq!(
            event.payload.get("approval_source").and_then(Value::as_str),
            Some("codex_desktop_guardian")
        );
        assert_eq!(
            event.payload.get("actionable").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            event.payload.get("title").and_then(Value::as_str),
            Some("Run Node REPL")
        );
    }

    #[test]
    fn parses_guardian_assessment_resolution_with_same_request_id() {
        let line = r#"{"timestamp":"2026-05-06T03:20:20.000Z","type":"event_msg","payload":{"type":"guardian_assessment","id":"g1","target_item_id":"call_123","turn_id":"turn_abc","status":"approved","action":{"type":"mcp_tool_call","server":"node_repl","tool_name":"js"}}}"#;
        let event = event_from_jsonl_line(line).expect("guardian event");

        assert_eq!(event.event, AgentEventKind::PostToolUse);
        assert_eq!(
            event.request_id.as_deref(),
            Some("codex-guardian:g1:call_123")
        );
    }

    #[test]
    fn parses_codex_cli_shell_permission_from_function_call_as_external_approval() {
        let line = r#"{"timestamp":"2026-05-06T04:40:51.965Z","type":"response_item","payload":{"type":"function_call","name":"shell_command","arguments":"{\"command\":\"Set-Content -LiteralPath 'C:\\\\Users\\\\ASUS\\\\Desktop\\\\test\\\\probe.txt' -Value probe\",\"workdir\":\"C:\\\\Users\\\\ASUS\\\\Desktop\\\\test\",\"sandbox_permissions\":\"require_escalated\",\"justification\":\"Create file\"}","call_id":"call_cli_1"}}"#;

        let event = event_from_jsonl_line(line).expect("cli approval event");

        assert_eq!(event.source, AgentSource::Codex);
        assert_eq!(event.event, AgentEventKind::PermissionRequest);
        assert_eq!(event.session_id, "call_cli_1");
        assert_eq!(
            event.request_id.as_deref(),
            Some("codex-cli-shell:call_cli_1")
        );
        assert_eq!(event.cwd.as_deref(), Some("C:\\Users\\ASUS\\Desktop\\test"));
        assert_eq!(
            event.payload.get("approval_source").and_then(Value::as_str),
            Some("codex_cli_shell_permission")
        );
        assert_eq!(
            event.payload.get("actionable").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            event.payload.get("title").and_then(Value::as_str),
            Some("Set-Content -LiteralPath 'C:\\Users\\ASUS\\Desktop\\test\\probe.txt' -Value probe")
        );
    }

    #[test]
    fn parses_codex_cli_shell_permission_resolution_with_same_request_id() {
        let line = r#"{"timestamp":"2026-05-06T04:41:10.000Z","type":"event_msg","payload":{"type":"exec_command_end","call_id":"call_cli_1","status":"completed"}}"#;

        let event = event_from_jsonl_line(line).expect("cli resolution event");

        assert_eq!(event.source, AgentSource::Codex);
        assert_eq!(event.event, AgentEventKind::PostToolUse);
        assert_eq!(event.session_id, "call_cli_1");
        assert_eq!(
            event.request_id.as_deref(),
            Some("codex-cli-shell:call_cli_1")
        );
    }

    #[test]
    fn parses_codex_cli_shell_permission_failure_with_same_request_id() {
        let line = r#"{"timestamp":"2026-05-06T04:41:10.000Z","type":"event_msg","payload":{"type":"exec_command_end","call_id":"call_cli_1","status":"failed"}}"#;

        let event = event_from_jsonl_line(line).expect("cli resolution event");

        assert_eq!(event.event, AgentEventKind::PostToolUseFailure);
        assert_eq!(
            event.request_id.as_deref(),
            Some("codex-cli-shell:call_cli_1")
        );
    }

    #[test]
    fn parses_bom_prefixed_session_meta() {
        let line = "\u{feff}{\"timestamp\":\"2026-05-05T02:52:11.496Z\",\"type\":\"session_meta\",\"payload\":{\"id\":\"bom-session\",\"cwd\":\"D:\\\\work\"}}";
        let event = event_from_jsonl_line(line).expect("event");
        assert_eq!(event.event, AgentEventKind::SessionStart);
        assert_eq!(event.session_id, "bom-session");
    }

    #[test]
    fn reads_events_from_transcript_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("rollout.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"timestamp":"2026-05-05T02:52:11.496Z","type":"session_meta","payload":{"id":"s1","cwd":"D:\\work"}}"#,
                "\n",
                r#"{"timestamp":"2026-05-05T02:52:15.604Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"done"}}"#,
                "\n"
            ),
        )
        .unwrap();
        let events = events_from_file(&path).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].event, AgentEventKind::SessionStart);
        assert_eq!(events[1].event, AgentEventKind::Stop);
    }

    #[test]
    fn discovers_recent_session_files() {
        let dir = tempfile::TempDir::new().unwrap();
        let nested = dir.path().join("2026").join("05").join("05");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("a.jsonl"), "{}\n").unwrap();
        std::fs::write(nested.join("b.txt"), "{}\n").unwrap();
        let files = discover_recent_session_files(dir.path(), 10);
        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].file_name().and_then(|s| s.to_str()),
            Some("a.jsonl")
        );
    }

    #[test]
    fn watcher_reads_only_appended_lines_after_seed() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("rollout.jsonl");
        std::fs::write(
            &path,
            r#"{"timestamp":"2026-05-05T02:52:11.496Z","type":"session_meta","payload":{"id":"old","cwd":"D:\\work"}}"#,
        )
        .unwrap();

        let mut watcher = CodexTranscriptWatcher::new();
        watcher.seed_root(dir.path(), 10);
        assert!(watcher.poll_root(dir.path(), 10).is_empty());

        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(
                concat!(
                    "\n",
                    r#"{"timestamp":"2026-05-05T02:52:12.000Z","type":"session_meta","payload":{"id":"new-session","cwd":"D:\\work"}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .unwrap();

        let events = watcher.poll_root(dir.path(), 10);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].session_id, "new-session");
    }

    #[test]
    fn watcher_seeds_existing_session_meta_without_replaying_history() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("rollout.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"timestamp":"2026-05-05T02:52:11.496Z","type":"session_meta","payload":{"id":"seeded-session","cwd":"D:\\work"}}"#,
                "\n"
            ),
        )
        .unwrap();

        let mut watcher = CodexTranscriptWatcher::new();
        watcher.seed_root(dir.path(), 10);
        assert!(watcher.poll_root(dir.path(), 10).is_empty());

        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(
                concat!(
                    r#"{"timestamp":"2026-05-05T02:52:15.604Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"turn-id","last_agent_message":"done"}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .unwrap();

        let events = watcher.poll_root(dir.path(), 10);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event, AgentEventKind::Stop);
        assert_eq!(events[0].session_id, "seeded-session");
    }

    #[test]
    fn watcher_maps_task_complete_to_file_session() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("rollout.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"timestamp":"2026-05-05T02:52:11.496Z","type":"session_meta","payload":{"id":"session-from-meta","cwd":"D:\\work"}}"#,
                "\n",
                r#"{"timestamp":"2026-05-05T02:52:15.604Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"turn-id","last_agent_message":"done"}}"#,
                "\n"
            ),
        )
        .unwrap();

        let mut watcher = CodexTranscriptWatcher::new();
        let events = watcher.poll_root(dir.path(), 10);

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].session_id, "session-from-meta");
        assert_eq!(events[1].event, AgentEventKind::Stop);
        assert_eq!(events[1].session_id, "session-from-meta");
    }

    #[test]
    fn watcher_maps_codex_cli_permission_to_file_session() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("rollout.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"timestamp":"2026-05-05T02:52:11.496Z","type":"session_meta","payload":{"id":"session-from-meta","cwd":"D:\\work"}}"#,
                "\n",
                r#"{"timestamp":"2026-05-06T04:40:51.965Z","type":"response_item","payload":{"type":"function_call","name":"shell_command","arguments":"{\"command\":\"Set-Content -LiteralPath 'C:\\\\Users\\\\ASUS\\\\Desktop\\\\test\\\\probe.txt' -Value probe\",\"workdir\":\"C:\\\\Users\\\\ASUS\\\\Desktop\\\\test\",\"sandbox_permissions\":\"require_escalated\",\"justification\":\"Create file\"}","call_id":"call_cli_1"}}"#,
                "\n"
            ),
        )
        .unwrap();

        let mut watcher = CodexTranscriptWatcher::new();
        let events = watcher.poll_root(dir.path(), 10);

        assert_eq!(events.len(), 2);
        assert_eq!(events[1].event, AgentEventKind::PermissionRequest);
        assert_eq!(events[1].session_id, "session-from-meta");
        assert_eq!(
            events[1].request_id.as_deref(),
            Some("codex-cli-shell:call_cli_1")
        );
    }
}
