use crate::events::{AgentEvent, AgentEventKind, AgentSource};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const PENDING_REQUEST_TTL_MS: i64 = 610_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    Active,
    RunningTool,
    WaitingForPermission,
    WaitingForUser,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentSession {
    pub session_id: String,
    pub source: AgentSource,
    pub status: SessionStatus,
    pub cwd: Option<String>,
    pub last_event_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingRequest {
    pub session_id: String,
    pub request_id: String,
    pub source: AgentSource,
    pub kind: String,
    pub created_at_ms: i64,
    pub payload: Value,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct IslandState {
    pub sessions: BTreeMap<String, AgentSession>,
    pub pending_requests: BTreeMap<String, PendingRequest>,
}

pub fn apply_event(state: &mut IslandState, event: AgentEvent) {
    state.prune_expired_pending_requests(event.timestamp_ms);

    let status = match event.event {
        AgentEventKind::PreToolUse => SessionStatus::RunningTool,
        AgentEventKind::PermissionRequest => SessionStatus::WaitingForPermission,
        AgentEventKind::AskUserQuestion => SessionStatus::WaitingForUser,
        AgentEventKind::SessionEnd | AgentEventKind::Stop => SessionStatus::Completed,
        AgentEventKind::PostToolUseFailure | AgentEventKind::StopFailure => SessionStatus::Failed,
        _ => SessionStatus::Active,
    };

    let session = state
        .sessions
        .entry(event.session_id.clone())
        .or_insert_with(|| AgentSession {
            session_id: event.session_id.clone(),
            source: event.source.clone(),
            status: SessionStatus::Active,
            cwd: event.cwd.clone(),
            last_event_ms: event.timestamp_ms,
        });

    session.status = status;
    session.cwd = event.cwd.clone().or_else(|| session.cwd.clone());
    session.last_event_ms = event.timestamp_ms;

    if matches!(
        event.event,
        AgentEventKind::PermissionRequest | AgentEventKind::AskUserQuestion
    ) {
        let request_id = event
            .request_id
            .clone()
            .unwrap_or_else(|| format!("{}:{}", event.session_id, event.timestamp_ms));
        state.pending_requests.insert(
            request_id.clone(),
            PendingRequest {
                session_id: event.session_id,
                request_id,
                source: event.source,
                kind: if event.event == AgentEventKind::AskUserQuestion {
                    "question".to_string()
                } else {
                    "permission".to_string()
                },
                created_at_ms: event.timestamp_ms,
                payload: event.payload,
            },
        );
    } else if matches!(
        event.event,
        AgentEventKind::PostToolUse | AgentEventKind::PostToolUseFailure
    ) && matches!(
        event.payload.get("approval_source").and_then(Value::as_str),
        Some("codex_desktop_guardian" | "codex_cli_shell_permission")
    ) {
        if let Some(request_id) = event.request_id {
            state.pending_requests.remove(&request_id);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    AllowOnce,
    AllowSession,
    Deny,
    AlwaysAllow,
    OpenTerminal,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PermissionResponse {
    pub continue_run: bool,
    pub message: Option<String>,
    pub answers: Option<Value>,
}

impl IslandState {
    pub fn add_pending_request(&mut self, session_id: &str, request_id: &str) {
        self.pending_requests.insert(
            request_id.to_string(),
            PendingRequest {
                session_id: session_id.to_string(),
                request_id: request_id.to_string(),
                source: crate::events::AgentSource::Codex,
                kind: "permission".to_string(),
                created_at_ms: 0,
                payload: Value::Null,
            },
        );
    }

    pub fn respond_to_permission(
        &mut self,
        request_id: &str,
        decision: PermissionDecision,
        answers: Option<Value>,
    ) -> Result<PermissionResponse, String> {
        let Some(request) = self.pending_requests.remove(request_id) else {
            return Err(format!("permission request not found: {request_id}"));
        };
        if let Some(session) = self.sessions.get_mut(&request.session_id) {
            session.status = SessionStatus::Active;
        }
        Ok(PermissionResponse {
            continue_run: matches!(
                decision,
                PermissionDecision::AllowOnce
                    | PermissionDecision::AllowSession
                    | PermissionDecision::AlwaysAllow
            ),
            message: None,
            answers,
        })
    }

    pub fn prune_expired_pending_requests(&mut self, now_ms: i64) {
        let expired_session_ids: Vec<String> = self
            .pending_requests
            .iter()
            .filter_map(|(_, request)| {
                if now_ms.saturating_sub(request.created_at_ms) > PENDING_REQUEST_TTL_MS {
                    Some(request.session_id.clone())
                } else {
                    None
                }
            })
            .collect();

        self.pending_requests.retain(|_, request| {
            now_ms.saturating_sub(request.created_at_ms) <= PENDING_REQUEST_TTL_MS
        });

        for session_id in expired_session_ids {
            let still_waiting = self
                .pending_requests
                .values()
                .any(|request| request.session_id == session_id);
            if !still_waiting {
                if let Some(session) = self.sessions.get_mut(&session_id) {
                    if matches!(
                        session.status,
                        SessionStatus::WaitingForPermission | SessionStatus::WaitingForUser
                    ) {
                        session.status = SessionStatus::Active;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{AgentEvent, AgentEventKind, AgentSource};
    use serde_json::json;

    fn event(kind: AgentEventKind, timestamp_ms: i64) -> AgentEvent {
        AgentEvent {
            protocol_version: "agent-island.v1".to_string(),
            source: AgentSource::Claude,
            event: kind,
            session_id: "s1".to_string(),
            request_id: Some("r1".to_string()),
            cwd: None,
            timestamp_ms,
            terminal: None,
            payload: json!({}),
        }
    }

    #[test]
    fn prune_expired_pending_request_removes_stale_approval() {
        let mut state = IslandState::default();
        apply_event(&mut state, event(AgentEventKind::PermissionRequest, 1_000));

        state.prune_expired_pending_requests(1_000 + PENDING_REQUEST_TTL_MS + 1);

        assert!(state.pending_requests.is_empty());
        assert_eq!(state.sessions["s1"].status, SessionStatus::Active);
    }

    #[test]
    fn apply_event_prunes_stale_pending_before_new_snapshot() {
        let mut state = IslandState::default();
        apply_event(&mut state, event(AgentEventKind::PermissionRequest, 1_000));

        apply_event(
            &mut state,
            AgentEvent {
                request_id: None,
                timestamp_ms: 1_000 + PENDING_REQUEST_TTL_MS + 1,
                event: AgentEventKind::Heartbeat,
                ..event(AgentEventKind::Heartbeat, 1_000)
            },
        );

        assert!(state.pending_requests.is_empty());
        assert_eq!(state.sessions["s1"].status, SessionStatus::Active);
    }

    #[test]
    fn codex_desktop_guardian_resolution_removes_external_pending_request() {
        let mut state = IslandState::default();
        apply_event(
            &mut state,
            AgentEvent {
                source: AgentSource::Codex,
                request_id: Some("codex-guardian:g1:call_123".to_string()),
                payload: json!({ "approval_source": "codex_desktop_guardian" }),
                ..event(AgentEventKind::PermissionRequest, 1_000)
            },
        );
        assert_eq!(state.pending_requests.len(), 1);

        apply_event(
            &mut state,
            AgentEvent {
                source: AgentSource::Codex,
                request_id: Some("codex-guardian:g1:call_123".to_string()),
                payload: json!({ "approval_source": "codex_desktop_guardian" }),
                ..event(AgentEventKind::PostToolUse, 2_000)
            },
        );

        assert!(state.pending_requests.is_empty());
        assert_eq!(state.sessions["s1"].status, SessionStatus::Active);
    }

    #[test]
    fn codex_cli_shell_resolution_removes_external_pending_request() {
        let mut state = IslandState::default();
        apply_event(
            &mut state,
            AgentEvent {
                source: AgentSource::Codex,
                request_id: Some("codex-cli-shell:call_123".to_string()),
                payload: json!({
                    "approval_source": "codex_cli_shell_permission",
                    "actionable": false
                }),
                ..event(AgentEventKind::PermissionRequest, 1_000)
            },
        );
        assert_eq!(state.pending_requests.len(), 1);

        apply_event(
            &mut state,
            AgentEvent {
                source: AgentSource::Codex,
                request_id: Some("codex-cli-shell:call_123".to_string()),
                payload: json!({ "approval_source": "codex_cli_shell_permission" }),
                ..event(AgentEventKind::PostToolUse, 2_000)
            },
        );

        assert!(state.pending_requests.is_empty());
        assert_eq!(state.sessions["s1"].status, SessionStatus::Active);
    }
}
