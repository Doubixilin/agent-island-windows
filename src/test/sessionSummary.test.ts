import { describe, expect, it } from "vitest";
import { summarizeAgentSessions } from "../store/sessionSummary";
import type { SessionView } from "../store/sessionStore";

const session = (
  source: SessionView["source"],
  status: SessionView["status"],
  id: string,
): SessionView => ({
  source,
  status,
  session_id: id,
  cwd: null,
  last_event_ms: 1,
});

describe("sessionSummary", () => {
  it("groups sessions by agent source and hides completed sessions", () => {
    const summaries = summarizeAgentSessions([
      session("claude", "active", "c1"),
      session("claude", "running_tool", "c2"),
      session("claude", "waiting_for_permission", "c3"),
      session("kimi", "active", "k1"),
      session("codex", "completed", "o1"),
    ]);

    expect(summaries).toHaveLength(2);
    expect(summaries[0]).toMatchObject({
      source: "claude",
      count: 3,
      headline: "approval waiting",
      detail: "1 approval · 1 tool · 1 active",
    });
    expect(summaries[1]).toMatchObject({
      source: "kimi",
      count: 1,
      headline: "active",
      detail: "1 active",
    });
  });
});
