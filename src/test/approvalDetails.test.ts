import { describe, expect, it } from "vitest";
import { visibleApprovalDetailRequests } from "../store/approvalDetails";
import type { PendingRequestView } from "../store/sessionStore";

function request(requestId: string, createdAt: number): PendingRequestView {
  return {
    session_id: `session-${requestId}`,
    request_id: requestId,
    source: "kimi",
    kind: "permission",
    created_at_ms: createdAt,
  };
}

describe("visibleApprovalDetailRequests", () => {
  it("shows the primary approval in details when the user expands one waiting request", () => {
    const pending = [request("r1", 1000)];

    expect(visibleApprovalDetailRequests(pending, { expanded: true })).toEqual(pending);
  });

  it("keeps collapsed multi-approval details focused on overflow requests", () => {
    const pending = [request("new", 2000), request("old", 1000)];

    expect(visibleApprovalDetailRequests(pending, { expanded: false })).toEqual([pending[1]]);
  });
});
