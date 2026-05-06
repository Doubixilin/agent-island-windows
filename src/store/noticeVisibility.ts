export function shouldShowStatusNotice({
  notice,
  isIdle,
  pendingRequestCount,
}: {
  notice: string;
  isIdle: boolean;
  pendingRequestCount: number;
}): boolean {
  if (!notice || notice === "Ready." || isIdle) {
    return false;
  }
  return pendingRequestCount === 0;
}
