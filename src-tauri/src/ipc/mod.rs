pub mod diagnostics;
pub mod permission_response;
pub mod tcp_fallback;
pub mod terminal;

use crate::events::AgentEvent;
use crate::state::{apply_event, IslandState};

pub fn handle_event_json(state: &mut IslandState, payload: &str) -> Result<(), serde_json::Error> {
    parse_and_apply_event_json(state, payload).map(|_| ())
}

pub fn parse_and_apply_event_json(
    state: &mut IslandState,
    payload: &str,
) -> Result<AgentEvent, serde_json::Error> {
    let event: AgentEvent = serde_json::from_str(payload)?;
    apply_event(state, event.clone());
    Ok(event)
}
