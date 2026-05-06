import { applyAgentEvent, type SessionStateView } from "./sessionStore";
import type { AgentEvent } from "../types/events";

export interface AgentEventEnvelope {
  payload: AgentEvent;
}

export function createAgentEventHandler() {
  return (state: SessionStateView, event: AgentEventEnvelope): SessionStateView =>
    applyAgentEvent(state, event.payload);
}
