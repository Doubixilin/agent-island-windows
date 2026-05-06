import { describe, expect, it } from "vitest";
import { createAgentEventHandler } from "../store/agentEventStream";
import { emptySessionState } from "../store/sessionStore";
import type { AgentEvent } from "../types/events";

describe("agentEventStream", () => {
  it("applies incoming Tauri agent events to session state", () => {
    const event: AgentEvent = {
      protocol_version: "agent-island.v1",
      source: "claude",
      event: "SessionStart",
      session_id: "real-session",
      timestamp_ms: 1777953600000,
      terminal: null,
      payload: {},
    };
    const handle = createAgentEventHandler();

    const next = handle(emptySessionState(), { payload: event });

    expect(next.sessions["real-session"].source).toBe("claude");
    expect(next.sessions["real-session"].status).toBe("active");
  });
});
