import { describe, expect, it } from "vitest";
import { applyAgentEvent, applyPermissionDecision, emptySessionState } from "../store/sessionStore";

describe("sessionStore reducer", () => {
  it("creates a session from SessionStart", () => {
    const next = applyAgentEvent(emptySessionState(), {
      protocol_version: "agent-island.v1",
      source: "codex",
      event: "SessionStart",
      session_id: "s1",
      timestamp_ms: 1777953600000,
      payload: {},
    });
    expect(next.sessions.s1.status).toBe("active");
    expect(next.sessions.s1.source).toBe("codex");
  });

  it("marks permission request as waiting", () => {
    const next = applyAgentEvent(emptySessionState(), {
      protocol_version: "agent-island.v1",
      source: "claude",
      event: "PermissionRequest",
      session_id: "s2",
      request_id: "r1",
      cwd: "D:\\work",
      timestamp_ms: 1777953600001,
      payload: {},
    });
    expect(next.sessions.s2.status).toBe("waiting_for_permission");
    expect(next.pendingRequests.r1.session_id).toBe("s2");
    expect(next.pendingRequests.r1.cwd).toBe("D:\\work");
  });

  it("removes a pending request after permission decision", () => {
    const waiting = applyAgentEvent(emptySessionState(), {
      protocol_version: "agent-island.v1",
      source: "claude",
      event: "PermissionRequest",
      session_id: "s3",
      request_id: "r3",
      timestamp_ms: 1777953600002,
      payload: {},
    });

    const next = applyPermissionDecision(waiting, "r3");

    expect(next.pendingRequests.r3).toBeUndefined();
    expect(next.sessions.s3.status).toBe("active");
  });

  it("removes an external codex cli request after matching resolution event", () => {
    const waiting = applyAgentEvent(emptySessionState(), {
      protocol_version: "agent-island.v1",
      source: "codex",
      event: "PermissionRequest",
      session_id: "codex-session",
      request_id: "codex-cli-shell:call_1",
      timestamp_ms: 1777953600003,
      payload: {
        actionable: false,
        approval_source: "codex_cli_shell_permission",
      },
    });

    const next = applyAgentEvent(waiting, {
      protocol_version: "agent-island.v1",
      source: "codex",
      event: "PostToolUse",
      session_id: "codex-session",
      request_id: "codex-cli-shell:call_1",
      timestamp_ms: 1777953600004,
      payload: {
        approval_source: "codex_cli_shell_permission",
      },
    });

    expect(next.pendingRequests["codex-cli-shell:call_1"]).toBeUndefined();
    expect(next.sessions["codex-session"].status).toBe("active");
  });
});
