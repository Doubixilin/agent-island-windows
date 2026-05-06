import type { PendingRequestView } from "../store/sessionStore";
import { supportsSessionApproval } from "../store/approvalCapabilities";

type PermissionDecision = "allow_once" | "allow_session" | "deny";

const SOURCE_LABELS: Record<PendingRequestView["source"], string> = {
  claude: "Claude Code",
  codex: "Codex",
  kimi: "Kimi",
};

const EXTERNAL_APPROVAL_LABELS: Record<PendingRequestView["source"], string> = {
  claude: "Approve in Claude Code",
  codex: "Approve in Codex",
  kimi: "Approve in Kimi window",
};

export function ApprovalCard({
  request,
  onDecision,
}: {
  request: PendingRequestView;
  onDecision: (requestId: string, decision: PermissionDecision, answers?: Record<string, string>) => void;
}) {
  const question = request.kind === "question" ? request.question : null;
  const actionable = request.source === "claude" && request.actionable !== false;
  const title = typeof request.payload?.title === "string" ? request.payload.title : null;
  const message = typeof request.payload?.message === "string" ? request.payload.message : null;
  return (
    <section className="approval-card" aria-label={`${SOURCE_LABELS[request.source]} approval request`}>
      <div className="approval-copy">
        <strong>{SOURCE_LABELS[request.source]}</strong>
        <span>{question ? question.prompt : title ?? "Approval required"}</span>
      </div>
      {actionable ? (
        <div className="approval-actions">
          {question?.options.length ? (
            question.options.slice(0, 3).map((option) => (
              <button
                key={option}
                className="approval-allow"
                onClick={() => onDecision(request.request_id, "allow_once", { [question.prompt]: option })}
              >
                {option}
              </button>
            ))
          ) : (
            <>
              <button className="approval-allow" onClick={() => onDecision(request.request_id, "allow_once")}>Allow</button>
              {supportsSessionApproval(request) && (
                <button className="approval-session" onClick={() => onDecision(request.request_id, "allow_session")}>Session</button>
              )}
            </>
          )}
          <button className="approval-deny" onClick={() => onDecision(request.request_id, "deny")}>Deny</button>
        </div>
      ) : (
        <span className="approval-external">{message ?? EXTERNAL_APPROVAL_LABELS[request.source]}</span>
      )}
    </section>
  );
}
