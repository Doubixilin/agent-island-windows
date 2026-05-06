import type { PendingRequestView } from "./sessionStore";

export function supportsSessionApproval(request: PendingRequestView): boolean {
  if (request.source !== "claude") {
    return false;
  }

  const raw = request.payload?.raw;
  if (!raw || typeof raw !== "object") {
    return false;
  }

  const suggestions = (raw as Record<string, unknown>).permission_suggestions;
  if (!Array.isArray(suggestions)) {
    return false;
  }

  return suggestions.some(isClaudeSessionPermissionSuggestion);
}

function isClaudeSessionPermissionSuggestion(suggestion: unknown): boolean {
    if (!suggestion || typeof suggestion !== "object") {
      return false;
    }
    const entry = suggestion as Record<string, unknown>;
    if (entry.type === "addRules" || entry.type === "replaceRules") {
      return entry.behavior === "allow";
    }
    if (entry.type === "addDirectories") {
      return true;
    }
    if (entry.type === "setMode") {
      return typeof entry.mode === "string" && entry.mode !== "bypassPermissions";
    }
    return false;
}
