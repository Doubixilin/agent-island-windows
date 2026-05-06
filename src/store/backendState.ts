import type { AgentSource } from "../types/events";
import { questionFromPayload, type PendingRequestView, type SessionStateView, type SessionStatus, type SessionView } from "./sessionStore";

type BackendSessionStatus =
  | "Active"
  | "RunningTool"
  | "WaitingForPermission"
  | "WaitingForUser"
  | "Completed"
  | "Failed";

interface BackendSession {
  session_id: string;
  source: AgentSource;
  status: BackendSessionStatus;
  cwd?: string | null;
  last_event_ms: number;
}

interface BackendPendingRequest {
  session_id: string;
  request_id: string;
  source: AgentSource;
  kind?: "permission" | "question";
  created_at_ms: number;
  payload?: Record<string, unknown> | null;
}

export interface BackendIslandState {
  sessions: Record<string, BackendSession>;
  pending_requests: Record<string, BackendPendingRequest>;
}

const STATUS_MAP: Record<BackendSessionStatus, SessionStatus> = {
  Active: "active",
  RunningTool: "running_tool",
  WaitingForPermission: "waiting_for_permission",
  WaitingForUser: "waiting_for_user",
  Completed: "completed",
  Failed: "failed",
};

export function normalizeBackendState(snapshot: BackendIslandState): SessionStateView {
  const sessions: Record<string, SessionView> = {};
  for (const [sessionId, session] of Object.entries(snapshot.sessions ?? {})) {
    sessions[sessionId] = {
      session_id: session.session_id,
      source: session.source,
      status: STATUS_MAP[session.status] ?? "active",
      cwd: session.cwd ?? null,
      last_event_ms: session.last_event_ms,
    };
  }

  const pendingRequests: Record<string, PendingRequestView> = {};
  for (const [requestId, request] of Object.entries(snapshot.pending_requests ?? {})) {
    pendingRequests[requestId] = {
      session_id: request.session_id,
      request_id: request.request_id,
      source: request.source,
      kind: request.kind ?? "permission",
      cwd: sessions[request.session_id]?.cwd ?? null,
      created_at_ms: request.created_at_ms,
      actionable: request.source === "claude" && request.payload?.actionable !== false,
      payload: request.payload ?? null,
      question: questionFromPayload(request.payload),
    };
  }

  return { sessions, pendingRequests };
}
