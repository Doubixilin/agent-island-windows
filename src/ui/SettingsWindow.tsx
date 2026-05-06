import type { AgentSource } from "../types/events";
import { useState } from "react";

export interface HookHealthView {
  source: AgentSource;
  installed: boolean;
  config_path?: string | null;
  message: string;
}

export interface HookActionResultView {
  status: string;
  hook_count?: number | null;
  removed?: number | null;
  backup_path?: string | null;
  message: string;
}

interface SettingsWindowProps {
  hookHealth: HookHealthView[];
  message: string;
  onRefresh: () => void;
  onInstall: (source: AgentSource) => void;
  onUninstall: (source: AgentSource) => void;
  onRepair: (source: AgentSource) => void;
  onRestoreIntegrations: () => void;
}

export function SettingsWindow({
  hookHealth,
  message,
  onRefresh,
  onInstall,
  onUninstall,
  onRepair,
  onRestoreIntegrations,
}: SettingsWindowProps) {
  const [confirmingRestore, setConfirmingRestore] = useState(false);

  return (
    <section className="settings-panel" aria-label="Settings" data-no-drag>
      <div className="settings-heading">
        <h3>Agents</h3>
        <button onClick={onRefresh} className="settings-btn">Refresh</button>
      </div>
      {(["codex", "claude", "kimi"] as AgentSource[]).map((source) => {
        const health = hookHealth.find((h) => h.source === source);
        return (
          <div key={source} className="settings-agent-row">
            <div className="settings-agent-name">
              {source === "codex" ? "Codex" : source === "claude" ? "Claude Code" : "Kimi Code"}
            </div>
            <div className={health?.installed ? "hook-health is-installed" : "hook-health"}>
              {health?.message ?? "Unknown"}
            </div>
            {health?.config_path && <div className="hook-path">{health.config_path}</div>}
            <div className="settings-actions">
              {health?.installed ? (
                <button onClick={() => onUninstall(source)} className="settings-btn">Uninstall</button>
              ) : (
                <button onClick={() => onInstall(source)} className="settings-btn">Install</button>
              )}
              <button onClick={() => onRepair(source)} className="settings-btn">Repair</button>
            </div>
          </div>
        );
      })}

      <div className="settings-agent-row settings-risk-row">
        <div className="settings-agent-name">Restore / cleanup</div>
        <div className="hook-health">
          Remove Agent Island-managed hooks and delete the local bridge runtime.
        </div>
        <div className="settings-actions">
          <button
            type="button"
            className="settings-btn settings-danger-btn"
            onClick={() => setConfirmingRestore(true)}
          >
            Restore agent configs
          </button>
        </div>
        {confirmingRestore && (
          <div className="settings-risk-confirm" role="alert">
            <strong>Restore Agent Island changes?</strong>
            <p>
              This removes only Agent Island-managed entries from Claude, Codex, and Kimi configs,
              removes the local bridge files, and cleans up any legacy experimental Kimi takeover
              files if they exist. User-owned hooks are preserved when they do not contain the
              Agent Island marker.
            </p>
            <div className="settings-actions">
              <button
                type="button"
                className="settings-btn settings-danger-btn"
                onClick={() => {
                  setConfirmingRestore(false);
                  onRestoreIntegrations();
                }}
              >
                Restore now
              </button>
              <button
                type="button"
                className="settings-btn"
                onClick={() => setConfirmingRestore(false)}
              >
                Cancel
              </button>
            </div>
          </div>
        )}
      </div>

      <div className="settings-message">{message}</div>
    </section>
  );
}
