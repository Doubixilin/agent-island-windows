import type { WindowSettings } from "../store/windowSettings";

export function WindowControls({
  settings,
  onChange,
}: {
  settings: WindowSettings;
  onChange: (patch: Partial<WindowSettings>) => void;
}) {
  return (
    <div className="utility-menu" aria-label="Agent Island utilities" data-no-drag>
      <button
        className={settings.settingsOpen ? "is-active" : ""}
        title={settings.settingsOpen ? "Hide settings" : "Show settings"}
        aria-label={settings.settingsOpen ? "Hide settings" : "Show settings"}
        aria-pressed={settings.settingsOpen}
        onClick={() => onChange({ settingsOpen: !settings.settingsOpen })}
      >
        <span aria-hidden="true">Settings</span>
      </button>
      <button
        className={settings.diagnosticsOpen ? "is-active" : ""}
        title={settings.diagnosticsOpen ? "Hide diagnostics" : "Show diagnostics"}
        aria-label={settings.diagnosticsOpen ? "Hide diagnostics" : "Show diagnostics"}
        aria-pressed={settings.diagnosticsOpen}
        onClick={() => onChange({ diagnosticsOpen: !settings.diagnosticsOpen })}
      >
        <span aria-hidden="true">Diagnostics</span>
      </button>
      <button
        className={settings.alwaysOnTop ? "is-active" : ""}
        title={settings.alwaysOnTop ? "Disable pin to top" : "Pin to top"}
        aria-label={settings.alwaysOnTop ? "Disable pin to top" : "Pin to top"}
        aria-pressed={settings.alwaysOnTop}
        onClick={() => onChange({ alwaysOnTop: !settings.alwaysOnTop })}
      >
        <span aria-hidden="true">Pin</span>
      </button>
      <button
        className={settings.soundsEnabled ? "is-active" : ""}
        title={settings.soundsEnabled ? "Disable sounds" : "Enable sounds"}
        aria-label={settings.soundsEnabled ? "Disable sounds" : "Enable sounds"}
        aria-pressed={settings.soundsEnabled}
        onClick={() => onChange({ soundsEnabled: !settings.soundsEnabled })}
      >
        <span aria-hidden="true">Sound</span>
      </button>
    </div>
  );
}
