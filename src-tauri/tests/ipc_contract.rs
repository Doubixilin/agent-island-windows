use agent_island::events::AgentSource;
use agent_island::ipc::{handle_event_json, parse_and_apply_event_json};
use agent_island::state::{IslandState, SessionStatus};

#[test]
fn handle_event_json_updates_state() {
    let mut state = IslandState::default();
    let payload = r#"{
      "protocol_version":"agent-island.v1",
      "source":"codex",
      "event":"SessionStart",
      "session_id":"s-ipc",
      "request_id":null,
      "cwd":"D:\\work",
      "timestamp_ms":1777953600000,
      "terminal":null,
      "payload":{"raw":{}}
    }"#;

    handle_event_json(&mut state, payload).expect("event handled");
    let session = state.sessions.get("s-ipc").expect("session");
    assert_eq!(session.source, AgentSource::Codex);
    assert_eq!(session.status, SessionStatus::Active);
}

#[test]
fn parse_and_apply_event_json_returns_event_for_frontend_emit() {
    let mut state = IslandState::default();
    let payload = r#"{
      "protocol_version":"agent-island.v1",
      "source":"claude",
      "event":"PermissionRequest",
      "session_id":"s-emit",
      "request_id":"r-emit",
      "cwd":"D:\\work",
      "timestamp_ms":1777953600001,
      "terminal":null,
      "payload":{"raw":{}}
    }"#;

    let event = parse_and_apply_event_json(&mut state, payload).expect("event handled");

    assert_eq!(event.session_id, "s-emit");
    assert_eq!(state.pending_requests.len(), 1);
}
