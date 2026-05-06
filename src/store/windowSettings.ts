export interface WindowSettings {
  alwaysOnTop: boolean;
  soundsEnabled: boolean;
  diagnosticsOpen: boolean;
  settingsOpen: boolean;
  compact: boolean;
  themeMode: "auto";
}

const WINDOW_SETTINGS_VERSION = 2;

export const DEFAULT_WINDOW_SETTINGS: WindowSettings = {
  alwaysOnTop: false,
  soundsEnabled: false,
  diagnosticsOpen: false,
  settingsOpen: false,
  compact: false,
  themeMode: "auto",
};

export function updateWindowSettings(
  current: WindowSettings,
  patch: Partial<WindowSettings>,
): WindowSettings {
  return { ...current, ...patch };
}

export function parseWindowSettings(raw: string | null): WindowSettings {
  if (!raw) {
    return DEFAULT_WINDOW_SETTINGS;
  }
  try {
    const parsed = JSON.parse(raw) as Partial<WindowSettings> & {
      settingsVersion?: number;
    };
    const hasPinnedPreference = parsed.settingsVersion === WINDOW_SETTINGS_VERSION;

    return {
      ...DEFAULT_WINDOW_SETTINGS,
      alwaysOnTop: hasPinnedPreference
        ? parsed.alwaysOnTop ?? DEFAULT_WINDOW_SETTINGS.alwaysOnTop
        : DEFAULT_WINDOW_SETTINGS.alwaysOnTop,
      soundsEnabled: parsed.soundsEnabled ?? DEFAULT_WINDOW_SETTINGS.soundsEnabled,
      diagnosticsOpen: parsed.diagnosticsOpen ?? DEFAULT_WINDOW_SETTINGS.diagnosticsOpen,
      settingsOpen: parsed.settingsOpen ?? DEFAULT_WINDOW_SETTINGS.settingsOpen,
      compact: parsed.compact ?? DEFAULT_WINDOW_SETTINGS.compact,
      themeMode: parsed.themeMode === "auto" ? parsed.themeMode : DEFAULT_WINDOW_SETTINGS.themeMode,
    };
  } catch {
    return DEFAULT_WINDOW_SETTINGS;
  }
}

export function serializeWindowSettings(settings: WindowSettings): string {
  return JSON.stringify({
    ...settings,
    settingsVersion: WINDOW_SETTINGS_VERSION,
  });
}
