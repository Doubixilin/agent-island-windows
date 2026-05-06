import { describe, expect, it } from "vitest";
import { deriveIslandPresentation } from "../store/islandPresentation";
import type { SessionStateView } from "../store/sessionStore";

const emptyState: SessionStateView = {
  sessions: {},
  pendingRequests: {},
};

describe("deriveIslandPresentation", () => {
  it("uses idle mode when nothing is running", () => {
    const result = deriveIslandPresentation(emptyState, { expanded: false });

    expect(result.mode).toBe("idle");
    expect(result.primaryCount).toBe(0);
    expect(result.title).toBe("Ready");
    expect(result.subtitle).toBe("No agents running");
    expect(result.statusText).toBe("All clear");
    expect(result.iconSource).toBe("windows");
    expect(result.showApprovalActions).toBe(false);
  });

  it("uses running mode and puts useful status in the middle of the pill", () => {
    const result = deriveIslandPresentation({
      ...emptyState,
      sessions: {
        "codex-1": {
          session_id: "codex-1",
          source: "codex",
          status: "running_tool",
          cwd: "D:/demo",
          last_event_ms: 1000,
        },
        "codex-2": {
          session_id: "codex-2",
          source: "codex",
          status: "active",
          cwd: "D:/demo",
          last_event_ms: 900,
        },
      },
    }, { expanded: false });

    expect(result.mode).toBe("running");
    expect(result.primaryCount).toBe(0);
    expect(result.runningCount).toBe(2);
    expect(result.title).toBe("Agent Island");
    expect(result.subtitle).toBe("2 agents running");
    expect(result.statusText).toBe("Codex 2");
    expect(result.iconSource).toBe("windows");
    expect(result.showApprovalActions).toBe(false);
  });

  it("uses approval mode and makes approval count the primary number", () => {
    const result = deriveIslandPresentation({
      ...emptyState,
      sessions: {
        "claude-1": {
          session_id: "claude-1",
          source: "claude",
          status: "waiting_for_permission",
          cwd: "D:/demo",
          last_event_ms: 1100,
        },
      },
      pendingRequests: {
        "request-1": {
          request_id: "request-1",
          source: "claude",
          session_id: "claude-1",
          cwd: "D:/demo",
          created_at_ms: 1100,
        },
      },
    }, { expanded: false });

    expect(result.mode).toBe("approval");
    expect(result.primaryCount).toBe(1);
    expect(result.runningCount).toBe(1);
    expect(result.title).toBe("Claude Code");
    expect(result.subtitle).toBe("1 approval waiting");
    expect(result.statusText).toBe("approval waiting");
    expect(result.iconSource).toBe("claude");
    expect(result.showApprovalActions).toBe(true);
  });

  it("marks details visible only when running or approval mode is expanded", () => {
    const collapsed = deriveIslandPresentation(emptyState, { expanded: false });
    const expanded = deriveIslandPresentation({
      ...emptyState,
      sessions: {
        "kimi-1": {
          session_id: "kimi-1",
          source: "kimi",
          status: "active",
          cwd: "D:/demo",
          last_event_ms: 1000,
        },
      },
    }, { expanded: true });

    expect(collapsed.showDetails).toBe(false);
    expect(expanded.showDetails).toBe(true);
  });

  it("does not double count synthetic process sessions when real sessions exist for the same source", () => {
    const result = deriveIslandPresentation({
      ...emptyState,
      sessions: {
        "codex-real": {
          session_id: "codex-real",
          source: "codex",
          status: "active",
          cwd: "D:/demo",
          last_event_ms: 2000,
        },
        "process:codex": {
          session_id: "process:codex",
          source: "codex",
          status: "active",
          cwd: null,
          last_event_ms: 2500,
        },
        "process:claude": {
          session_id: "process:claude",
          source: "claude",
          status: "active",
          cwd: null,
          last_event_ms: 2400,
        },
      },
    }, { expanded: false });

    expect(result.runningCount).toBe(2);
    expect(result.subtitle).toBe("2 agents running");
  });
});
