import { describe, expect, it } from "vitest";
import { normalizeBackendState } from "../store/backendState";

describe("backendState", () => {
  it("hydrates frontend state from backend IslandState snapshot", () => {
    const state = normalizeBackendState({
      sessions: {
        "s1": {
          session_id: "s1",
          source: "claude",
          status: "WaitingForPermission",
          cwd: "D:\\work",
          last_event_ms: 1777953600000,
        },
      },
      pending_requests: {
        "r1": {
          session_id: "s1",
          request_id: "r1",
          source: "claude",
          kind: "question",
          created_at_ms: 1777953600000,
          payload: {
            raw: {
              tool_input: {
                questions: [
                  {
                    question: "Which framework?",
                    options: [{ label: "React" }, { label: "Vue" }],
                  },
                ],
              },
            },
          },
        },
      },
    });

    expect(state.sessions.s1.status).toBe("waiting_for_permission");
    expect(state.pendingRequests.r1.cwd).toBe("D:\\work");
    expect(state.pendingRequests.r1.question?.options).toEqual(["React", "Vue"]);
  });
});
