import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import { visibleApprovalDetailRequests } from "../store/approvalDetails";
import { deriveIslandPresentation } from "../store/islandPresentation";
import { shouldShowStatusNotice } from "../store/noticeVisibility";
import type { SessionStateView } from "../store/sessionStore";
import type { WindowSettings } from "../store/windowSettings";
import { AgentIcon } from "./AgentIcon";
import { ApprovalCard } from "./ApprovalCard";
import { DiagnosticsPanel } from "./DiagnosticsPanel";
import { SessionList } from "./SessionList";
import { SettingsWindow, type HookHealthView } from "./SettingsWindow";
import { WindowControls } from "./WindowControls";

export function Island({
  state,
  settings,
  onSettingsChange,
  onPermissionDecision,
  hookHealth,
  hookMessage,
  onRefreshHooks,
  onInstallHook,
  onUninstallHook,
  onRepairHook,
  onRestoreIntegrations,
  notice,
  onExportDiagnostics,
}: {
  state: SessionStateView;
  settings: WindowSettings;
  onSettingsChange: (patch: Partial<WindowSettings>) => void;
  onPermissionDecision: (requestId: string, decision: "allow_once" | "allow_session" | "deny", answers?: Record<string, string>) => void;
  hookHealth: HookHealthView[];
  hookMessage: string;
  onRefreshHooks: () => void;
  onInstallHook: (source: HookHealthView["source"]) => void;
  onUninstallHook: (source: HookHealthView["source"]) => void;
  onRepairHook: (source: HookHealthView["source"]) => void;
  onRestoreIntegrations: () => void;
  notice: string;
  onExportDiagnostics: () => void;
}) {
  const shellRef = useRef<HTMLElement>(null);
  const pendingRequests = Object.values(state.pendingRequests).sort((a, b) => b.created_at_ms - a.created_at_ms);
  const primaryRequest = pendingRequests[0];
  const primaryRequestActionable = primaryRequest?.source === "claude" && primaryRequest?.actionable !== false;
  const [expanded, setExpanded] = useState(false);
  const [toolsOpen, setToolsOpen] = useState(false);
  const detailRequests = visibleApprovalDetailRequests(pendingRequests, { expanded });
  const presentation = deriveIslandPresentation(state, { expanded });
  const theme = presentation.theme;
  const isIdle = presentation.mode === "idle";
  const shouldShowNotice = shouldShowStatusNotice({
    notice,
    isIdle,
    pendingRequestCount: pendingRequests.length,
  });
  const themeStyle = {
    "--theme-accent": theme.accent,
    "--theme-accent-soft": theme.accentSoft,
    "--theme-accent-text": theme.accentText,
    "--theme-secondary": theme.secondary,
  } as CSSProperties;

  const handleDragStart = (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0) {
      return;
    }

    const target = event.target as HTMLElement;
    if (target.closest("button, [data-no-drag]")) {
      return;
    }

    getCurrentWindow().startDragging().catch(() => undefined);
  };

  useEffect(() => {
    const element = shellRef.current;
    if (!element) {
      return undefined;
    }

    let animationFrame = 0;
    const appWindow = getCurrentWindow();
    const resizeToContent = () => {
      window.cancelAnimationFrame(animationFrame);
      animationFrame = window.requestAnimationFrame(() => {
        const rect = element.getBoundingClientRect();
        const styles = window.getComputedStyle(element);
        const marginX = Number.parseFloat(styles.marginLeft) + Number.parseFloat(styles.marginRight);
        const marginY = Number.parseFloat(styles.marginTop) + Number.parseFloat(styles.marginBottom);
        const width = Math.ceil(rect.width + marginX);
        const height = Math.ceil(rect.height + marginY);
        appWindow.setSize(new LogicalSize(width, height)).catch(() => undefined);
      });
    };

    resizeToContent();

    if (typeof ResizeObserver === "undefined") {
      return () => window.cancelAnimationFrame(animationFrame);
    }

    const observer = new ResizeObserver(resizeToContent);
    observer.observe(element);

    return () => {
      observer.disconnect();
      window.cancelAnimationFrame(animationFrame);
    };
  }, []);

  const toggleDetails = () => {
    if (presentation.mode !== "idle") {
      setExpanded((value) => !value);
    }
  };

  const handleStatusKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      toggleDetails();
    }
  };

  return (
    <main
      ref={shellRef}
      className={[
        "island-shell",
        `is-${presentation.mode}`,
        expanded ? "is-expanded" : "",
        toolsOpen ? "has-tools" : "",
      ].filter(Boolean).join(" ")}
      data-theme={theme.id}
      style={themeStyle}
      aria-label="Agent Island"
      onPointerDown={handleDragStart}
    >
      <div
        className="island-status"
        role={presentation.mode === "idle" ? undefined : "button"}
        tabIndex={presentation.mode === "idle" ? undefined : 0}
        data-no-drag={presentation.mode === "idle" ? undefined : true}
        aria-expanded={presentation.mode === "idle" ? undefined : expanded}
        onClick={toggleDetails}
        onKeyDown={handleStatusKeyDown}
      >
        <AgentIcon source={presentation.iconSource} />
        <span className="status-copy">
          <span className="status-title">{presentation.title}</span>
          <small>{presentation.subtitle}</small>
        </span>
        <span className="status-middle">
          {presentation.showApprovalActions && primaryRequest && primaryRequestActionable ? (
            <span className="inline-approval-actions" data-no-drag>
              {primaryRequest.kind === "question" && primaryRequest.question?.options[0] ? (
                <button
                  type="button"
                  className="inline-allow"
                  onClick={(event) => {
                    event.stopPropagation();
                    onPermissionDecision(primaryRequest.request_id, "allow_once", {
                      [primaryRequest.question!.prompt]: primaryRequest.question!.options[0],
                    });
                  }}
                >
                  {primaryRequest.question.options[0]}
                </button>
              ) : (
                <button
                  type="button"
                  className="inline-allow"
                  onClick={(event) => {
                    event.stopPropagation();
                    onPermissionDecision(primaryRequest.request_id, "allow_once");
                  }}
                >
                  Allow
                </button>
              )}
              <button
                type="button"
                className="inline-deny"
                onClick={(event) => {
                  event.stopPropagation();
                  onPermissionDecision(primaryRequest.request_id, "deny");
                }}
              >
                Deny
              </button>
            </span>
          ) : presentation.showApprovalActions && primaryRequest ? (
            <span className="inline-external-approval">
              {typeof primaryRequest.payload?.title === "string" ? primaryRequest.payload.title : "Open in agent"}
            </span>
          ) : (
            presentation.statusText
          )}
        </span>
        <strong aria-label={
          presentation.primaryCount > 0
            ? `${presentation.primaryCount} approval${presentation.primaryCount === 1 ? "" : "s"} waiting`
            : `${presentation.runningCount} agent${presentation.runningCount === 1 ? "" : "s"} running`
        }>
          {presentation.primaryCount > 0 ? presentation.primaryCount : presentation.runningCount}
        </strong>
        <button
          type="button"
          className="utility-trigger"
          data-no-drag
          title={toolsOpen ? "Hide tools" : "Show tools"}
          aria-label={toolsOpen ? "Hide tools" : "Show tools"}
          onClick={(event) => {
            event.stopPropagation();
            setToolsOpen((open) => !open);
          }}
          data-open={toolsOpen ? "true" : "false"}
        >
          ...
        </button>
      </div>
      {toolsOpen && (
        <div className="utility-panel" data-no-drag>
          <WindowControls settings={settings} onChange={onSettingsChange} />
        </div>
      )}
      {presentation.showDetails && detailRequests.length > 0 && (
        <div className="approval-stack" data-no-drag>
          {detailRequests.map((request) => (
          <ApprovalCard
            key={request.request_id}
            request={request}
            onDecision={onPermissionDecision}
          />
          ))}
        </div>
      )}
      {settings.settingsOpen && (
        <SettingsWindow
          hookHealth={hookHealth}
          message={hookMessage}
          onRefresh={onRefreshHooks}
          onInstall={onInstallHook}
          onUninstall={onUninstallHook}
          onRepair={onRepairHook}
          onRestoreIntegrations={onRestoreIntegrations}
        />
      )}
      {presentation.showDetails && pendingRequests.length === 0 && (
        <SessionList sessions={Object.values(state.sessions).filter((session) => session.status !== "completed")} />
      )}
      {settings.diagnosticsOpen && (
        <DiagnosticsPanel
          onExport={onExportDiagnostics}
          messages={["Export recent hook, bridge, and transcript diagnostics."]}
        />
      )}
      {shouldShowNotice && !isIdle && <div className="status-notice" data-no-drag>{notice}</div>}
    </main>
  );
}
