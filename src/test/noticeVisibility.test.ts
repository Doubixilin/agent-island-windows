import { describe, expect, it } from "vitest";
import { shouldShowStatusNotice } from "../store/noticeVisibility";

describe("shouldShowStatusNotice", () => {
  it("hides stale decision notices while approvals are pending", () => {
    expect(shouldShowStatusNotice({
      notice: "Approval denied.",
      isIdle: false,
      pendingRequestCount: 2,
    })).toBe(false);
  });

  it("shows actionable status notices only when no approval is waiting", () => {
    expect(shouldShowStatusNotice({
      notice: "Approval denied.",
      isIdle: false,
      pendingRequestCount: 0,
    })).toBe(true);
  });

  it("hides idle and ready notices", () => {
    expect(shouldShowStatusNotice({
      notice: "Ready.",
      isIdle: false,
      pendingRequestCount: 0,
    })).toBe(false);
    expect(shouldShowStatusNotice({
      notice: "Diagnostics exported.",
      isIdle: true,
      pendingRequestCount: 0,
    })).toBe(false);
  });
});
