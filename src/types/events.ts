export type AgentSource = "codex" | "claude" | "kimi";

export type AgentEventKind =
  | "SessionStart"
  | "PreToolUse"
  | "PostToolUse"
  | "PostToolUseFailure"
  | "Stop"
  | "StopFailure"
  | "Notification"
  | "PreCompact"
  | "SubagentStart"
  | "SubagentStop"
  | "PermissionRequest"
  | "UserPromptSubmit"
  | "AskUserQuestion"
  | "QuotaUpdate"
  | "TerminalChanged"
  | "Heartbeat"
  | "Unknown";

export interface AgentEvent {
  protocol_version: "agent-island.v1";
  source: AgentSource;
  event: AgentEventKind;
  session_id: string;
  request_id?: string | null;
  cwd?: string | null;
  timestamp_ms: number;
  terminal?: {
    pid?: number | null;
    window_title?: string | null;
    pane_id?: string | null;
  } | null;
  payload: Record<string, unknown>;
}
