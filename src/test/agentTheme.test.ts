import { describe, expect, it } from "vitest";
import { resolveAgentTheme } from "../store/agentTheme";
import type { SessionStateView } from "../store/sessionStore";

const baseState: SessionStateView = { sessions: {}, pendingRequests: {} };

describe("agentTheme", () => {
  it("uses the Windows blue theme when there are no active sessions", () => {
    const theme = resolveAgentTheme(baseState);

    expect(theme.id).toBe("windows");
    expect(theme.title).toBe("Agent Island");
    expect(theme.logo).toBe("island");
    expect(theme.subtitle).toBe("No approval waiting");
  });

  it("keeps the Windows blue theme when sessions are running without approvals", () => {
    const state: SessionStateView = {
      ...baseState,
      sessions: {
        s1: {
          session_id: "s1",
          source: "claude",
          status: "active",
          last_event_ms: 1,
        },
      },
    };

    const theme = resolveAgentTheme(state);

    expect(theme.id).toBe("windows");
    expect(theme.title).toBe("Agent Island");
    expect(theme.subtitle).toBe("No approval waiting");
  });

  it("does not let the newest active agent take over the top theme", () => {
    const state: SessionStateView = {
      ...baseState,
      sessions: {
        older: {
          session_id: "older",
          source: "claude",
          status: "active",
          last_event_ms: 1,
        },
        newer: {
          session_id: "newer",
          source: "kimi",
          status: "running_tool",
          last_event_ms: 3,
        },
      },
    };

    expect(resolveAgentTheme(state).id).toBe("windows");
  });

  it("uses the approval source theme before the stable Windows theme", () => {
    const state: SessionStateView = {
      sessions: {
        s1: {
          session_id: "s1",
          source: "codex",
          status: "waiting_for_permission",
          last_event_ms: 2,
        },
      },
      pendingRequests: {
        a1: {
          request_id: "a1",
          session_id: "s1",
          source: "codex",
          created_at_ms: 2,
        },
      },
    };

    const theme = resolveAgentTheme(state);

    expect(theme.id).toBe("codex");
    expect(theme.agentLabel).toBe("Codex");
    expect(theme.title).toBe("Codex");
    expect(theme.subtitle).toBe("1 approval waiting");
  });
});
