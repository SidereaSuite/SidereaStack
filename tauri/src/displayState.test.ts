import { beforeEach, describe, expect, it, vi } from "vitest";

// How the image windows are displayed (SIDEREA-268) without a window: Rust (`api`) is replaced, so what is tested is what the functions
// decide — which windows change, when a new picture is asked for, and what the settings and the live preview switch do.
const api = vi.hoisted(() => ({
  errorText: (error: unknown) => String(error),
  setAutoStretch: vi.fn(),
  setLinkedChannels: vi.fn(),
  startPreview: vi.fn(),
  cancelPreview: vi.fn(),
  setShowsBefore: vi.fn(),
  setMinimumSize: vi.fn(() => Promise.resolve()),
}));
vi.mock("./api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getName: vi.fn(), getVersion: vi.fn() }));
vi.mock("./frames/lifecycle", () => ({ askBeforeQuit: () => Promise.resolve(true), saveBeforeLeaving: () => Promise.resolve(), saveFrames: () => Promise.resolve() }));
vi.mock("./theme", () => ({ showAppearance: vi.fn(), showTextSize: vi.fn(), startTheme: vi.fn(), storedTextSize: () => 100 }));

import { DEFAULT_SETTINGS } from "./logic/settings";
import { applySettings } from "./projectState";
import { selectModule, setAutoStretch, setLinkedChannels, setLivePreview, setValue, state, toggleAutoStretch, toggleLinkedChannels } from "./state";

const document = {
  generation: 1, name: "m31.fits", path: "/sky/m31.fits", width: 10, height: 10, channels: 3, readMs: 0, stretchMs: 0, pyramidMs: 0, fields: [],
  autoStretch: false, linkedChannels: true,
};
const windowOf = (id: string) => ({ id, doc: { ...document, name: id }, revision: 0, box: { w: 0, h: 0 } });
const canvas = { desktops: [{ windows: [{ id: "w1", isMinimized: false, state: "normal" }, { id: "w2", isMinimized: false, state: "normal" }], activeId: "w1" }], activeIndex: 0, labels: [""], canAdd: true };

beforeEach(() => {
  vi.clearAllMocks();
  state.windows = { w1: windowOf("w1"), w2: windowOf("w2"), w3: windowOf("w3") } as never;
  state.canvas = canvas as never;
  state.settings = { ...DEFAULT_SETTINGS };
  state.livePreview = true;
  state.selectedId = null;
  state.notice = null;
  api.setAutoStretch.mockImplementation((id: string) => Promise.resolve([id]));
  api.setLinkedChannels.mockResolvedValue(undefined);
  api.startPreview.mockResolvedValue(undefined);
  api.cancelPreview.mockResolvedValue(undefined);
  api.setShowsBefore.mockResolvedValue(undefined);
});

describe("auto-stretch of a window", () => {
  it("is switched in Rust and shown in the window, which asks for a new picture", async () => {
    await setAutoStretch("w2", true);
    expect(api.setAutoStretch).toHaveBeenCalledWith("w2", true);
    expect(state.windows.w2!.doc.autoStretch).toBe(true);
    expect(state.windows.w2!.revision).toBe(1);
    expect(state.windows.w1!.doc.autoStretch).toBe(false);
    expect(state.windows.w1!.revision).toBe(0);
  });

  it("follows in every window Rust says it switched (a linked compare group)", async () => {
    api.setAutoStretch.mockResolvedValue(["w1", "w3"]);
    await setAutoStretch("w1", true);
    expect(state.windows.w1!.doc.autoStretch).toBe(true);
    expect(state.windows.w3!.doc.autoStretch).toBe(true);
    expect(state.windows.w3!.revision).toBe(1);
    expect(state.windows.w2!.doc.autoStretch).toBe(false);
  });

  it("keeps the window as it was and says why when Rust refuses", async () => {
    api.setAutoStretch.mockRejectedValue("This image window is not open.");
    await setAutoStretch("w1", true);
    expect(state.windows.w1!.doc.autoStretch).toBe(false);
    expect(state.notice).toBe("This image window is not open.");
  });

  it("is toggled for the active window by the menu item and the key", async () => {
    await toggleAutoStretch();
    expect(api.setAutoStretch).toHaveBeenCalledWith("w1", true);
    expect(state.windows.w1!.doc.autoStretch).toBe(true);
    await toggleAutoStretch();
    expect(api.setAutoStretch).toHaveBeenLastCalledWith("w1", false);
    await toggleAutoStretch("w3");
    expect(api.setAutoStretch).toHaveBeenLastCalledWith("w3", true);
  });

  it("does nothing without an image window", async () => {
    state.windows = {} as never;
    await toggleAutoStretch();
    expect(api.setAutoStretch).not.toHaveBeenCalled();
  });
});

describe("linked channels of a window", () => {
  it("are switched in Rust for this window only and shown at once", async () => {
    await setLinkedChannels("w2", false);
    expect(api.setLinkedChannels).toHaveBeenCalledWith("w2", false);
    expect(state.windows.w2!.doc.linkedChannels).toBe(false);
    expect(state.windows.w2!.revision).toBe(1);
    expect(state.windows.w1!.doc.linkedChannels).toBe(true);
  });

  it("are toggled for the active window by the menu item and the toolbar switch", async () => {
    await toggleLinkedChannels();
    expect(api.setLinkedChannels).toHaveBeenCalledWith("w1", false);
    await toggleLinkedChannels();
    expect(api.setLinkedChannels).toHaveBeenLastCalledWith("w1", true);
  });
});

describe("the settings that start a session", () => {
  it("decide whether the live preview is on when the app starts", () => {
    applySettings({ ...DEFAULT_SETTINGS, livePreview: false }, true);
    expect(state.livePreview).toBe(false);
    applySettings({ ...DEFAULT_SETTINGS, livePreview: true }, true);
    expect(state.livePreview).toBe(true);
  });

  it("leave a switch the person made alone when the settings change later", () => {
    setLivePreview(false);
    applySettings({ ...DEFAULT_SETTINGS, livePreview: true });
    expect(state.livePreview).toBe(false);
  });
});

describe("the live preview switch", () => {
  beforeEach(() => {
    state.modules = [{ id: "builtin.x", name: "X", parameters: [] }] as never;
    selectModule("builtin.x");
    vi.clearAllMocks();
  });

  it("runs the preview of the open module while it is on", () => {
    setValue("amount", { number: 1 });
    expect(api.startPreview).toHaveBeenCalledTimes(1);
  });

  it("stops the preview that runs and starts none while it is off", () => {
    setLivePreview(false);
    expect(api.cancelPreview).toHaveBeenCalled();
    expect(api.setShowsBefore).toHaveBeenCalledWith(false);
    setValue("amount", { number: 2 });
    expect(api.startPreview).not.toHaveBeenCalled();
  });

  it("starts the preview of the open module again when it is turned on", () => {
    setLivePreview(false);
    setLivePreview(true);
    expect(api.startPreview).toHaveBeenCalledTimes(1);
  });
});
