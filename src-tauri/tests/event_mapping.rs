use agent_island::events::{AgentEvent, AgentEventKind, AgentSource};
use agent_island::state::{apply_event, IslandState, SessionStatus};
use serde_json::json;

fn event(kind: AgentEventKind) -> AgentEvent {
    AgentEvent {
        protocol_version: "agent-island.v1".to_string(),
        source: AgentSource::Codex,
        event: kind,
        session_id: "session-1".to_string(),
        request_id: None,
        cwd: Some(r"D:\work\agent-island".to_string()),
        timestamp_ms: 1777953600000,
        terminal: None,
        payload: json!({"raw": {"ok": true}}),
    }
}

#[test]
fn session_start_creates_active_session() {
    let mut state = IslandState::default();
    apply_event(&mut state, event(AgentEventKind::SessionStart));
    let session = state.sessions.get("session-1").expect("session exists");
    assert_eq!(session.source, AgentSource::Codex);
    assert_eq!(session.status, SessionStatus::Active);
}

#[test]
fn permission_request_marks_session_waiting() {
    let mut state = IslandState::default();
    apply_event(&mut state, event(AgentEventKind::SessionStart));
    apply_event(&mut state, event(AgentEventKind::PermissionRequest));
    let session = state.sessions.get("session-1").expect("session exists");
    assert_eq!(session.status, SessionStatus::WaitingForPermission);
    assert_eq!(state.pending_requests.len(), 1);
}

#[test]
fn stop_marks_session_completed() {
    let mut state = IslandState::default();
    apply_event(&mut state, event(AgentEventKind::SessionStart));
    apply_event(&mut state, event(AgentEventKind::Stop));
    let session = state.sessions.get("session-1").expect("session exists");
    assert_eq!(session.status, SessionStatus::Completed);
}

#[test]
fn session_end_marks_session_completed() {
    let mut state = IslandState::default();
    apply_event(&mut state, event(AgentEventKind::SessionStart));
    apply_event(&mut state, event(AgentEventKind::SessionEnd));
    let session = state.sessions.get("session-1").expect("session exists");
    assert_eq!(session.status, SessionStatus::Completed);
}

#[test]
fn post_tool_use_failure_marks_session_failed() {
    let mut state = IslandState::default();
    apply_event(&mut state, event(AgentEventKind::SessionStart));
    apply_event(&mut state, event(AgentEventKind::PostToolUseFailure));
    let session = state.sessions.get("session-1").expect("session exists");
    assert_eq!(session.status, SessionStatus::Failed);
}
