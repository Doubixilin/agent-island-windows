import { describe, expect, it } from "vitest";
import {
  DEFAULT_WINDOW_SETTINGS,
  parseWindowSettings,
  serializeWindowSettings,
  updateWindowSettings,
} from "../store/windowSettings";

describe("windowSettings", () => {
  it("falls back to defaults for invalid storage", () => {
    expect(parseWindowSettings("{not-json")).toEqual(DEFAULT_WINDOW_SETTINGS);
  });

  it("merges stored settings with defaults", () => {
    expect(parseWindowSettings('{"soundsEnabled":true}')).toEqual({
      ...DEFAULT_WINDOW_SETTINGS,
      soundsEnabled: true,
    });
  });

  it("migrates legacy pinning back to the current default", () => {
    expect(parseWindowSettings('{"alwaysOnTop":true}')).toEqual({
      ...DEFAULT_WINDOW_SETTINGS,
      alwaysOnTop: false,
    });
  });

  it("keeps explicit pinning from current settings", () => {
    expect(parseWindowSettings('{"settingsVersion":2,"alwaysOnTop":true}')).toEqual({
      ...DEFAULT_WINDOW_SETTINGS,
      alwaysOnTop: true,
    });
  });

  it("restores the settings panel visibility", () => {
    expect(parseWindowSettings('{"settingsVersion":2,"settingsOpen":true}')).toEqual({
      ...DEFAULT_WINDOW_SETTINGS,
      settingsOpen: true,
    });
  });

  it("updates and serializes settings", () => {
    const updated = updateWindowSettings(DEFAULT_WINDOW_SETTINGS, {
      soundsEnabled: true,
      diagnosticsOpen: true,
      settingsOpen: true,
    });
    expect(JSON.parse(serializeWindowSettings(updated))).toMatchObject({
      soundsEnabled: true,
      diagnosticsOpen: true,
      settingsOpen: true,
      themeMode: "auto",
      settingsVersion: 2,
    });
  });
});
