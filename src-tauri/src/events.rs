use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentSource {
    Codex,
    Claude,
    Kimi,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentEventKind {
    SessionStart,
    SessionEnd,
    PreToolUse,
    PostToolUse,
    PostToolUseFailure,
    Stop,
    StopFailure,
    Notification,
    PreCompact,
    PostCompact,
    SubagentStart,
    SubagentStop,
    PermissionRequest,
    UserPromptSubmit,
    AskUserQuestion,
    QuotaUpdate,
    TerminalChanged,
    Heartbeat,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalRef {
    pub pid: Option<u32>,
    pub window_title: Option<String>,
    pub pane_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentEvent {
    pub protocol_version: String,
    pub source: AgentSource,
    pub event: AgentEventKind,
    pub session_id: String,
    pub request_id: Option<String>,
    pub cwd: Option<String>,
    pub timestamp_ms: i64,
    pub terminal: Option<TerminalRef>,
    pub payload: Value,
}
