import agentIslandIcon from "../assets/icons/agent-island.png";
import aiderIcon from "../assets/icons/aider.png";
import claudeIcon from "../assets/icons/claude.png";
import codexIcon from "../assets/icons/codex.png";
import copilotIcon from "../assets/icons/copilot.png";
import cursorIcon from "../assets/icons/cursor.png";
import geminiIcon from "../assets/icons/gemini.png";
import kimiIcon from "../assets/icons/kimi.png";
import opencodeIcon from "../assets/icons/opencode.png";
import qwenIcon from "../assets/icons/qwen.png";
import type { AgentSource } from "../types/events";

export type FutureAgentIconSource =
  | "gemini"
  | "copilot"
  | "cursor"
  | "qwen"
  | "opencode"
  | "aider";

export type AgentIconSource = AgentSource | "windows" | FutureAgentIconSource;

const ICONS: Record<AgentIconSource, string> = {
  windows: agentIslandIcon,
  codex: codexIcon,
  claude: claudeIcon,
  kimi: kimiIcon,
  gemini: geminiIcon,
  copilot: copilotIcon,
  cursor: cursorIcon,
  qwen: qwenIcon,
  opencode: opencodeIcon,
  aider: aiderIcon,
};

const LABELS: Record<AgentIconSource, string> = {
  windows: "Agent Island",
  codex: "Codex",
  claude: "Claude Code",
  kimi: "Kimi",
  gemini: "Gemini CLI",
  copilot: "GitHub Copilot",
  cursor: "Cursor",
  qwen: "Qwen Code",
  opencode: "OpenCode",
  aider: "Aider",
};

export function AgentIcon({
  source,
  size = "normal",
}: {
  source: AgentIconSource;
  size?: "normal" | "small";
}) {
  return (
    <span className={["agent-icon", `is-${source}`, size === "small" ? "is-small" : ""].filter(Boolean).join(" ")}>
      <img src={ICONS[source]} alt="" aria-hidden="true" draggable={false} />
      <span className="sr-only">{LABELS[source]}</span>
    </span>
  );
}
