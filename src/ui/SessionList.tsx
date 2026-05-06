import type { SessionView } from "../store/sessionStore";
import { agentThemeForSource } from "../store/agentTheme";
import { summarizeAgentSessions } from "../store/sessionSummary";
import { AgentIcon } from "./AgentIcon";
import type { CSSProperties } from "react";

export function SessionList({ sessions }: { sessions: SessionView[] }) {
  const summaries = summarizeAgentSessions(sessions);
  if (summaries.length === 0) {
    return null;
  }
  return (
    <ul className="session-list">
      {summaries.map((summary) => {
        const theme = agentThemeForSource(summary.source);
        return (
        <li
          key={summary.source}
          style={{
            "--row-accent": theme.accent,
            "--row-accent-soft": theme.accentSoft,
            "--row-accent-text": theme.accentText,
          } as CSSProperties}
        >
          <AgentIcon source={summary.source} size="small" />
          <span className="session-agent">
            {summary.source === "claude"
              ? "Claude Code"
              : summary.source === "codex"
                ? "Codex"
                : "Kimi"}
            <em>{summary.detail}</em>
          </span>
          <span className="session-count">{summary.count}</span>
          <strong>{summary.headline}</strong>
        </li>
        );
      })}
    </ul>
  );
}
