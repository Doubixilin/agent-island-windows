use agent_island::state::{IslandState, PermissionDecision};
use serde_json::json;

#[test]
fn permission_response_removes_pending_request() {
    let mut state = IslandState::default();
    state.add_pending_request("s1", "r1");
    let response = state
        .respond_to_permission("r1", PermissionDecision::AllowOnce, None)
        .expect("known request should be accepted");
    assert!(response.continue_run);
    assert!(state.pending_requests.get("r1").is_none());
}

#[test]
fn permission_response_rejects_unknown_request() {
    let mut state = IslandState::default();

    let response = state.respond_to_permission("missing", PermissionDecision::AllowOnce, None);

    assert!(response.is_err());
}

#[test]
fn permission_response_preserves_question_answers() {
    let mut state = IslandState::default();
    state.add_pending_request("s1", "r1");

    let response = state
        .respond_to_permission(
            "r1",
            PermissionDecision::AllowOnce,
            Some(json!({"Which framework?":"React"})),
        )
        .expect("known request should be accepted");

    assert_eq!(response.answers, Some(json!({"Which framework?":"React"})));
}
