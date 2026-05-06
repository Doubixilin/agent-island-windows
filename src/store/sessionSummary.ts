import type { AgentSource } from "../types/events";
import type { SessionStatus, SessionView } from "./sessionStore";

export interface AgentSessionSummary {
  source: AgentSource;
  count: number;
  priority: number;
  headline: string;
  detail: string;
}

const STATUS_PRIORITY: Record<SessionStatus, number> = {
  waiting_for_permission: 5,
  waiting_for_user: 4,
  running_tool: 3,
  active: 2,
  failed: 1,
  completed: 0,
};

export function summarizeAgentSessions(sessions: SessionView[]): AgentSessionSummary[] {
  const groups = new Map<AgentSource, SessionView[]>();
  for (const session of sessions) {
    if (session.status === "completed") {
      continue;
    }
    groups.set(session.source, [...(groups.get(session.source) ?? []), session]);
  }

  return Array.from(groups.entries())
    .map(([source, items]) => {
      const counts = countStatuses(items);
      const priority = Math.max(...items.map((item) => STATUS_PRIORITY[item.status]));
      return {
        source,
        count: items.length,
        priority,
        headline: headlineForCounts(counts),
        detail: detailForCounts(counts),
      };
    })
    .sort((a, b) => b.priority - a.priority || b.count - a.count || a.source.localeCompare(b.source));
}

function countStatuses(sessions: SessionView[]): Record<SessionStatus, number> {
  const counts: Record<SessionStatus, number> = {
    active: 0,
    running_tool: 0,
    waiting_for_permission: 0,
    waiting_for_user: 0,
    completed: 0,
    failed: 0,
  };
  for (const session of sessions) {
    counts[session.status] += 1;
  }
  return counts;
}

function headlineForCounts(counts: Record<SessionStatus, number>): string {
  if (counts.waiting_for_permission > 0) {
    return "approval waiting";
  }
  if (counts.waiting_for_user > 0) {
    return "asking user";
  }
  if (counts.running_tool > 0) {
    return "running tool";
  }
  if (counts.active > 0) {
    return "active";
  }
  if (counts.failed > 0) {
    return "failed";
  }
  return "idle";
}

function detailForCounts(counts: Record<SessionStatus, number>): string {
  const parts = [
    formatPart(counts.waiting_for_permission, "approval"),
    formatPart(counts.waiting_for_user, "question"),
    formatPart(counts.running_tool, "tool"),
    formatPart(counts.active, "active"),
    formatPart(counts.failed, "failed"),
  ].filter(Boolean);
  return parts.join(" · ");
}

function formatPart(count: number, label: string): string {
  if (count === 0) {
    return "";
  }
  return `${count} ${label}${count === 1 ? "" : "s"}`;
}
