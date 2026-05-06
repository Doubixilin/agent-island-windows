import { resolveAgentTheme } from "./agentTheme";
import { summarizeAgentSessions } from "./sessionSummary";
import type { SessionStateView } from "./sessionStore";
import type { AgentSource } from "../types/events";

export type IslandMode = "idle" | "running" | "approval";

export interface IslandPresentation {
  mode: IslandMode;
  theme: ReturnType<typeof resolveAgentTheme>;
  title: string;
  subtitle: string;
  statusText: string;
  primaryCount: number;
  runningCount: number;
  showApprovalActions: boolean;
  showDetails: boolean;
  dominantSource?: AgentSource;
  iconSource: AgentSource | "windows";
}

export function deriveIslandPresentation(
  state: SessionStateView,
  options: { expanded: boolean },
): IslandPresentation {
  const pendingRequests = Object.values(state.pendingRequests).sort(
    (a, b) => b.created_at_ms - a.created_at_ms,
  );
  const rawActiveSessions = Object.values(state.sessions).filter(
    (session) => session.status !== "completed" && session.status !== "failed",
  );
  const sourcesWithRealSessions = new Set(
    rawActiveSessions
      .filter((session) => !isSyntheticProcessSession(session.session_id, session.source))
      .map((session) => session.source),
  );
  const activeSessions = rawActiveSessions.filter(
    (session) => !isSyntheticProcessSession(session.session_id, session.source)
      || !sourcesWithRealSessions.has(session.source),
  );
  const summaries = summarizeAgentSessions(activeSessions);
  const dominantSource = pendingRequests[0]?.source ?? summaries[0]?.source;
  const theme = resolveAgentTheme(state);
  const runningCount = activeSessions.length;

  if (pendingRequests.length > 0) {
    const request = pendingRequests[0];
    return {
      mode: "approval",
      theme,
      title: theme.title,
      subtitle: `${pendingRequests.length} approval${pendingRequests.length === 1 ? "" : "s"} waiting`,
      statusText: "approval waiting",
      primaryCount: pendingRequests.length,
      runningCount,
      showApprovalActions: true,
      showDetails: options.expanded || pendingRequests.length > 1,
      dominantSource,
      iconSource: request.source,
    };
  }

  if (runningCount > 0) {
    return {
      mode: "running",
      theme,
      title: "Agent Island",
      subtitle: `${runningCount} agent${runningCount === 1 ? "" : "s"} running`,
      statusText: summaryText(summaries),
      primaryCount: 0,
      runningCount,
      showApprovalActions: false,
      showDetails: options.expanded,
      dominantSource,
      iconSource: "windows",
    };
  }

  return {
    mode: "idle",
    theme,
    title: "Ready",
    subtitle: "No agents running",
    statusText: "All clear",
    primaryCount: 0,
    runningCount: 0,
    showApprovalActions: false,
    showDetails: false,
    dominantSource,
    iconSource: "windows",
  };
}

function summaryText(summaries: ReturnType<typeof summarizeAgentSessions>): string {
  if (summaries.length === 0) {
    return "All clear";
  }
  return summaries
    .slice(0, 2)
    .map((summary) => `${agentShortLabel(summary.source)} ${summary.count}`)
    .join(" · ");
}

function agentShortLabel(source: AgentSource): string {
  return source === "claude" ? "Claude" : source === "codex" ? "Codex" : "Kimi";
}

function isSyntheticProcessSession(sessionId: string, source: AgentSource): boolean {
  return sessionId === `process:${source}`;
}
