import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { createAgentEventHandler } from "./store/agentEventStream";
import { Island } from "./ui/Island";
import { applyPermissionDecision, emptySessionState } from "./store/sessionStore";
import { normalizeBackendState, type BackendIslandState } from "./store/backendState";
import type { HookActionResultView, HookHealthView } from "./ui/SettingsWindow";
import {
  DEFAULT_WINDOW_SETTINGS,
  parseWindowSettings,
  serializeWindowSettings,
  updateWindowSettings,
  type WindowSettings,
} from "./store/windowSettings";
import type { AgentEvent } from "./types/events";
import "./App.css";

const initialState = emptySessionState();

interface RestoreSummaryView {
  message: string;
  errors: string[];
}

export default function App() {
  const [state, setState] = useState(initialState);
  const [hookHealth, setHookHealth] = useState<HookHealthView[]>([]);
  const [hookMessage, setHookMessage] = useState("Hook status not checked yet.");
  const [notice, setNotice] = useState("Ready.");
  const [settings, setSettings] = useState<WindowSettings>(() => {
    if (typeof localStorage === "undefined") {
      return DEFAULT_WINDOW_SETTINGS;
    }
    return parseWindowSettings(localStorage.getItem("agent-island-window-settings"));
  });

  useEffect(() => {
    localStorage.setItem("agent-island-window-settings", serializeWindowSettings(settings));
    const appWindow = getCurrentWindow();
    appWindow.setAlwaysOnTop(settings.alwaysOnTop).catch(() => undefined);
  }, [settings]);

  useEffect(() => {
    const handleAgentEvent = createAgentEventHandler();
    let disposed = false;
    const syncState = () => {
      invoke<BackendIslandState>("get_state")
        .then((snapshot) => {
          if (!disposed) {
            setState(normalizeBackendState(snapshot));
          }
        })
        .catch((error) => {
          if (!disposed) {
            setNotice(`State sync failed: ${String(error)}`);
          }
        });
    };
    const unlisten = listen<AgentEvent>("agent-event", (event) => {
      setState((current) => handleAgentEvent(current, event));
    });
    const unlistenNotice = listen<string>("agent-notice", (event) => {
      setNotice(event.payload);
    });
    unlisten
      .then(() => syncState())
      .catch((error) => setNotice(`State sync failed: ${String(error)}`));
    const syncInterval = window.setInterval(syncState, 5_000);

    return () => {
      disposed = true;
      window.clearInterval(syncInterval);
      unlisten.then((dispose) => dispose()).catch(() => undefined);
      unlistenNotice.then((dispose) => dispose()).catch(() => undefined);
    };
  }, []);

  const refreshHookHealth = async () => {
    const health = await invoke<HookHealthView[]>("hook_health");
    setHookHealth(health);
    return health;
  };

  useEffect(() => {
    if (settings.settingsOpen) {
      refreshHookHealth()
        .then(() => setHookMessage("Hook status refreshed."))
        .catch((error) => setHookMessage(String(error)));
    }
  }, [settings.settingsOpen]);

  const handlePermissionDecision = async (
    requestId: string,
    decision: "allow_once" | "allow_session" | "deny",
    answers?: Record<string, string>,
  ) => {
    try {
      await invoke("respond_to_permission", { requestId, decision, answers: answers ?? null });
      setState((current) => applyPermissionDecision(current, requestId));
      setNotice(`Approval ${decision === "allow_once" ? "allowed" : "denied"}.`);
    } catch (error) {
      setNotice(`Approval failed: ${String(error)}`);
    }
  };

  const handleHookAction = async (
    action: "install" | "uninstall" | "repair",
    source: HookHealthView["source"],
  ) => {
    setHookMessage(`${action} ${source}...`);
    try {
      const result = await invoke<HookActionResultView>(`${action}_hook`, { source });
      await refreshHookHealth();
      setHookMessage(`${source}: ${result.message}`);
      setNotice(`${source}: ${result.message}`);
    } catch (error) {
      await refreshHookHealth().catch(() => undefined);
      setHookMessage(`${source}: ${String(error)}`);
      setNotice(`${source}: ${String(error)}`);
    }
  };

  const handleExportDiagnostics = async () => {
    try {
      const result = await invoke<{ path: string; message: string }>("export_diagnostics");
      setNotice(`${result.message}: ${result.path}`);
    } catch (error) {
      setNotice(`Diagnostics export failed: ${String(error)}`);
    }
  };

  const handleRestoreIntegrations = async () => {
    setHookMessage("Restoring Agent Island-managed integrations...");
    try {
      const result = await invoke<RestoreSummaryView>("restore_agent_island_integrations");
      await refreshHookHealth().catch(() => undefined);
      setHookMessage(result.message);
      setNotice(result.message);
    } catch (error) {
      setHookMessage(`Restore failed: ${String(error)}`);
      setNotice(`Restore failed: ${String(error)}`);
    }
  };

  return (
    <Island
      state={state}
      settings={settings}
      onSettingsChange={(patch) => setSettings((current) => updateWindowSettings(current, patch))}
      onPermissionDecision={handlePermissionDecision}
      hookHealth={hookHealth}
      hookMessage={hookMessage}
      onRefreshHooks={refreshHookHealth}
      onInstallHook={(source) => handleHookAction("install", source)}
      onUninstallHook={(source) => handleHookAction("uninstall", source)}
      onRepairHook={(source) => handleHookAction("repair", source)}
      onRestoreIntegrations={handleRestoreIntegrations}
      notice={notice}
      onExportDiagnostics={handleExportDiagnostics}
    />
  );
}
