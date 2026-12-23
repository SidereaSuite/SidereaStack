import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// The language of the window follows the settings (SIDEREA-252): what `applySettings` does with the `language` setting, and the order in which
// the window tells Rust what "System" means. Rust, the dialogs and the theme are replaced.
const calls = vi.hoisted(() => [] as string[]);
const api = vi.hoisted(() => ({
  errorText: (error: unknown) => String(error),
  setSystemLanguage: vi.fn((code: string) => {
    calls.push(`setSystemLanguage:${code}`);
    return Promise.resolve(code);
  }),
  settingsGet: vi.fn(() => {
    calls.push("settingsGet");
    return Promise.resolve({ language: "de" });
  }),
  homeFolder: vi.fn(() => Promise.resolve(null)),
  viewerAvailable: vi.fn(() => Promise.resolve(false)),
  projectCurrent: vi.fn(() => Promise.resolve(null)),
  recentProjects: vi.fn(() => Promise.resolve([])),
  modules: vi.fn(() => {
    calls.push("modules");
    return Promise.resolve([]);
  }),
  canvasState: vi.fn(() => Promise.resolve({})),
}));
vi.mock("./api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => undefined)) }));
vi.mock("@tauri-apps/api/app", () => ({ getName: vi.fn(), getVersion: vi.fn() }));
vi.mock("./frames/lifecycle", () => ({ askBeforeQuit: () => Promise.resolve(true), saveBeforeLeaving: () => Promise.resolve(), saveFrames: () => Promise.resolve() }));
vi.mock("./theme", () => ({ showAppearance: vi.fn(), showTextSize: vi.fn(), startTheme: vi.fn(), storedTextSize: () => 100 }));

import { language, setLanguage } from "./i18n";
import { DEFAULT_SETTINGS } from "./logic/settings";
import { applySettings, startApp } from "./projectState";
import { state } from "./state";

beforeEach(() => {
  calls.length = 0;
  setLanguage("en");
  state.settings = { ...DEFAULT_SETTINGS };
});
afterEach(() => vi.unstubAllGlobals());

describe("applySettings and the language", () => {
  it("shows the language the setting names", () => {
    vi.stubGlobal("navigator", { languages: ["en-US"], language: "en-US" });
    applySettings({ ...DEFAULT_SETTINGS, language: "de" });
    expect(language.value).toBe("de");
    applySettings({ ...DEFAULT_SETTINGS, language: "en" });
    expect(language.value).toBe("en");
  });

  it("follows the system language for the setting 'system'", () => {
    vi.stubGlobal("navigator", { languages: ["de-DE", "en"], language: "de-DE" });
    applySettings({ ...DEFAULT_SETTINGS, language: "system" });
    expect(language.value).toBe("de");
  });

  it("keeps the setting for the next start", () => {
    const store = new Map<string, string>();
    vi.stubGlobal("localStorage", { getItem: (key: string) => store.get(key) ?? null, setItem: (key: string, value: string) => void store.set(key, value) });
    applySettings({ ...DEFAULT_SETTINGS, language: "de" });
    expect([...store.values()]).toEqual(["de"]);
  });
});

describe("startApp and the language", () => {
  it("tells Rust what the system language is before it reads the settings, then reads the Rust texts again once", async () => {
    vi.stubGlobal("navigator", { languages: ["de-DE"], language: "de-DE" });
    vi.stubGlobal("window", { addEventListener: vi.fn() });
    await startApp();
    expect(calls.slice(0, 2)).toEqual(["setSystemLanguage:de", "settingsGet"]);
    expect(language.value).toBe("de");
    await vi.waitFor(() => expect(calls).toContain("modules"));
  });
});
