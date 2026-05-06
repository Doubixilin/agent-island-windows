import type { AgentEvent, AgentSource } from "../types/events";

export type SessionStatus =
  | "active"
  | "running_tool"
  | "waiting_for_permission"
  | "waiting_for_user"
  | "completed"
  | "failed";

export interface SessionView {
  session_id: string;
  source: AgentSource;
  status: SessionStatus;
  cwd?: string | null;
  last_event_ms: number;
}

export interface PendingRequestView {
  session_id: string;
  request_id: string;
  source: AgentSource;
  kind?: "permission" | "question";
  cwd?: string | null;
  created_at_ms: number;
  actionable?: boolean;
  payload?: Record<string, unknown> | null;
  question?: {
    prompt: string;
    options: string[];
  } | null;
}

export interface SessionStateView {
  sessions: Record<string, SessionView>;
  pendingRequests: Record<string, PendingRequestView>;
}

export function emptySessionState(): SessionStateView {
  return { sessions: {}, pendingRequests: {} };
}

export function applyAgentEvent(state: SessionStateView, event: AgentEvent): SessionStateView {
  const status: SessionStatus =
    event.event === "PreToolUse"
      ? "running_tool"
      : event.event === "PermissionRequest"
        ? "waiting_for_permission"
        : event.event === "AskUserQuestion"
          ? "waiting_for_user"
          : event.event === "Stop"
            ? "completed"
            : event.event === "StopFailure"
              ? "failed"
              : "active";

  const session: SessionView = {
    session_id: event.session_id,
    source: event.source,
    status,
    cwd: event.cwd ?? state.sessions[event.session_id]?.cwd ?? null,
    last_event_ms: event.timestamp_ms,
  };

  const pendingRequests = { ...state.pendingRequests };
  if (event.event === "PermissionRequest" || event.event === "AskUserQuestion") {
    const requestId = event.request_id ?? `${event.session_id}:${event.timestamp_ms}`;
    pendingRequests[requestId] = {
      session_id: event.session_id,
      request_id: requestId,
      source: event.source,
      kind: event.event === "AskUserQuestion" ? "question" : "permission",
      cwd: session.cwd,
      created_at_ms: event.timestamp_ms,
      actionable: event.source === "claude" && event.payload?.actionable !== false,
      payload: event.payload,
      question: questionFromPayload(event.payload),
    };
  } else if (
    (event.event === "PostToolUse" || event.event === "PostToolUseFailure")
    && event.request_id
    && isExternalCodexApprovalPayload(event.payload)
  ) {
    delete pendingRequests[event.request_id];
  }

  return {
    sessions: { ...state.sessions, [event.session_id]: session },
    pendingRequests,
  };
}

export function questionFromPayload(payload: Record<string, unknown> | null | undefined): PendingRequestView["question"] {
  const raw = typeof payload === "object" && payload ? payload.raw : null;
  const toolInput = typeof raw === "object" && raw ? (raw as Record<string, unknown>).tool_input : null;
  const questions = typeof toolInput === "object" && toolInput
    ? (toolInput as Record<string, unknown>).questions
    : null;
  if (!Array.isArray(questions) || questions.length === 0) {
    return null;
  }
  const first = questions[0] as Record<string, unknown>;
  const prompt = typeof first.question === "string" ? first.question : "Question";
  const options = Array.isArray(first.options)
    ? first.options
        .map((option) => {
          if (typeof option === "string") {
            return option;
          }
          if (typeof option === "object" && option) {
            const label = (option as Record<string, unknown>).label;
            return typeof label === "string" ? label : null;
          }
          return null;
        })
        .filter((option): option is string => Boolean(option))
    : [];
  return { prompt, options };
}

function isExternalCodexApprovalPayload(payload: Record<string, unknown> | null | undefined): boolean {
  const source = payload?.approval_source;
  return source === "codex_desktop_guardian" || source === "codex_cli_shell_permission";
}

export function applyPermissionDecision(
  state: SessionStateView,
  requestId: string,
): SessionStateView {
  const request = state.pendingRequests[requestId];
  if (!request) {
    return state;
  }

  const pendingRequests = { ...state.pendingRequests };
  delete pendingRequests[requestId];

  const session = state.sessions[request.session_id];
  if (!session) {
    return { ...state, pendingRequests };
  }

  return {
    ...state,
    pendingRequests,
    sessions: {
      ...state.sessions,
      [request.session_id]: {
        ...session,
        status: "active",
      },
    },
  };
}
