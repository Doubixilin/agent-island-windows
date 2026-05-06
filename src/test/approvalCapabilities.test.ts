import { describe, expect, it } from "vitest";
import { supportsSessionApproval } from "../store/approvalCapabilities";
import type { PendingRequestView } from "../store/sessionStore";

function request(source: PendingRequestView["source"], payload?: PendingRequestView["payload"]): PendingRequestView {
  return {
    session_id: "s",
    request_id: "r",
    source,
    kind: "permission",
    created_at_ms: 1,
    payload,
  };
}

describe("supportsSessionApproval", () => {
  it("does not support Kimi session approvals in the public build", () => {
    expect(supportsSessionApproval(request("kimi"))).toBe(false);
  });

  it("supports Claude session approvals when Claude provides allow permission suggestions", () => {
    expect(
      supportsSessionApproval(
        request("claude", {
          raw: {
            permission_suggestions: [
              {
                behavior: "allow",
                destination: "localSettings",
                rules: [{ toolName: "Bash", ruleContent: "Get-ChildItem" }],
                type: "addRules",
              },
            ],
          },
        }),
      ),
    ).toBe(true);
  });

  it("supports Claude session approvals for directory permission suggestions", () => {
    expect(
      supportsSessionApproval(
        request("claude", {
          raw: {
            permission_suggestions: [
              {
                type: "addDirectories",
                directories: ["C:\\Users\\ASUS\\Desktop\\test"],
                destination: "localSettings",
              },
            ],
          },
        }),
      ),
    ).toBe(true);
  });

  it("does not show session approval for Claude requests without session-safe suggestions", () => {
    expect(supportsSessionApproval(request("claude", { raw: {} }))).toBe(false);
    expect(supportsSessionApproval(request("claude", { raw: { permission_suggestions: [{ behavior: "deny" }] } }))).toBe(false);
    expect(supportsSessionApproval(request("claude", { raw: { permission_suggestions: [{ type: "setMode", mode: "bypassPermissions" }] } }))).toBe(false);
  });

  it("does not support Codex session approvals", () => {
    expect(supportsSessionApproval(request("codex"))).toBe(false);
  });
});
