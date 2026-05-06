import type { AgentSource } from "../types/events";
import type { PendingRequestView, SessionStateView } from "./sessionStore";

export type AgentThemeId = "windows" | AgentSource | "approval";

export interface AgentTheme {
  id: AgentThemeId;
  title: string;
  subtitle: string;
  logo: string;
  agentLabel: string;
  accent: string;
  accentSoft: string;
  accentText: string;
  secondary: string;
}

const AGENT_THEMES: Record<AgentSource | "windows", Omit<AgentTheme, "id" | "subtitle">> = {
  windows: {
    title: "Agent Island",
    logo: "island",
    agentLabel: "Agent Island",
    accent: "#4a9ccf",
    accentSoft: "rgba(74, 156, 207, 0.16)",
    accentText: "#c7ecff",
    secondary: "#8cc9e8",
  },
  claude: {
    title: "Claude Code",
    logo: "claude",
    agentLabel: "Claude Code",
    accent: "#d08445",
    accentSoft: "rgba(208, 132, 69, 0.18)",
    accentText: "#ffd5aa",
    secondary: "#f0c08d",
  },
  codex: {
    title: "Codex",
    logo: "codex",
    agentLabel: "Codex",
    accent: "#a997ff",
    accentSoft: "rgba(169, 151, 255, 0.2)",
    accentText: "#ded8ff",
    secondary: "#d7caff",
  },
  kimi: {
    title: "Kimi",
    logo: "kimi",
    agentLabel: "Kimi",
    accent: "#8bdcff",
    accentSoft: "rgba(139, 220, 255, 0.16)",
    accentText: "#e8fbff",
    secondary: "#d9f7ff",
  },
};

export function resolveAgentTheme(state: SessionStateView): AgentTheme {
  const pendingRequests = Object.values(state.pendingRequests);

  if (pendingRequests.length > 0) {
    const request = newestPendingRequest(pendingRequests);
    const base = AGENT_THEMES[request.source];
    return {
      ...base,
      id: request.source,
      subtitle: `${pendingRequests.length} approval${pendingRequests.length === 1 ? "" : "s"} waiting`,
    };
  }

  return {
    ...AGENT_THEMES.windows,
    id: "windows",
    subtitle: "No approval waiting",
  };
}

export function agentThemeForSource(source: AgentSource | "windows"): AgentTheme {
  return {
    ...AGENT_THEMES[source],
    id: source,
    subtitle: "",
  };
}

function newestPendingRequest(requests: PendingRequestView[]): PendingRequestView {
  return requests.sort((a, b) => b.created_at_ms - a.created_at_ms)[0];
}
