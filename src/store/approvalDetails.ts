import type { PendingRequestView } from "./sessionStore";

export function visibleApprovalDetailRequests(
  pendingRequests: PendingRequestView[],
  options: { expanded: boolean },
): PendingRequestView[] {
  if (options.expanded) {
    return pendingRequests;
  }
  return pendingRequests.length > 1 ? pendingRequests.slice(1) : [];
}
