import { beforeEach, describe, expect, it, vi } from "vitest";

// Quitting with unsaved frames AND unsaved image edits (SIDEREA-257): two questions, one after the other. The real quit and the real Frames
// step run; only Rust is replaced, by a fake project that keeps its frame changes until a save writes them.
const rust = vi.hoisted(() => ({ dirty: true, saved: 0, discarded: 0 }));
const frameApi = vi.hoisted(() => ({
  snapshot: vi.fn(async () => ({ open: true, name: "M31", dirty: rust.dirty, importing: null })),
  save: vi.fn(async () => {
    rust.saved += 1;
    rust.dirty = false;
    return { open: true, name: "M31", dirty: false, importing: null };
  }),
  undo: vi.fn(async () => {
    rust.discarded += 1;
  }),
  closeLoupe: vi.fn(async () => undefined),
}));
const api = vi.hoisted(() => ({
  errorText: (error: unknown) => String(error),
  unsavedWindows: vi.fn(),
  projectSave: vi.fn(async () => "written"),
  quitApp: vi.fn(async () => undefined),
}));
vi.mock("./frames/api", () => frameApi);
vi.mock("./api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getName: vi.fn(), getVersion: vi.fn() }));
vi.mock("./theme", () => ({ showAppearance: vi.fn(), showTextSize: vi.fn(), startTheme: vi.fn(), storedTextSize: () => 100 }));

import { frames } from "./frames/state";
import { quitApp } from "./projectState";
import { answerQuestion, state } from "./state";

/** Answers the frames question (Save, Don't Save, Cancel) as soon as it is open. */
async function framesQuestion(answer: "save" | "discard" | "cancel"): Promise<void> {
  await vi.waitFor(() => expect(frames.saveQuestion).not.toBeNull());
  frames.saveQuestion?.resolve(answer);
}

/** Answers the question about the unsaved images: true discards them. */
async function imagesQuestion(discard: boolean): Promise<void> {
  await vi.waitFor(() => expect(state.question).not.toBeNull());
  answerQuestion(discard);
}

beforeEach(() => {
  vi.clearAllMocks();
  rust.dirty = true;
  rust.saved = 0;
  rust.discarded = 0;
  state.project = { path: "/p", name: "M31" };
  state.question = null;
  frames.saveQuestion = null;
  api.unsavedWindows.mockResolvedValue(["w1"]);
});

describe("quitting with unsaved frames and unsaved images", () => {
  it("Cancel in the second question keeps the app open", async () => {
    const quitting = quitApp();
    await framesQuestion("save");
    await imagesQuestion(false);
    await quitting;
    expect(api.quitApp).not.toHaveBeenCalled();
    expect(api.projectSave).not.toHaveBeenCalled();
  });

  it("Don't Save, then Cancel loses nothing: the frame changes are still there and the next quit asks again", async () => {
    const first = quitApp();
    await framesQuestion("discard");
    await imagesQuestion(false);
    await first;
    expect(api.quitApp).not.toHaveBeenCalled();
    expect(rust.dirty).toBe(true);
    expect(rust.saved).toBe(0);
    expect(rust.discarded).toBe(0);
    expect(frames.saveQuestion).toBeNull();

    // The changes were never given up, so quitting asks about them again, and Save now writes them.
    const second = quitApp();
    await framesQuestion("save");
    await imagesQuestion(true);
    await second;
    expect(rust.saved).toBe(1);
    expect(api.quitApp).toHaveBeenCalledOnce();
  });

  it("asks nothing about the images when the first question is cancelled", async () => {
    const quitting = quitApp();
    await framesQuestion("cancel");
    await quitting;
    expect(state.question).toBeNull();
    expect(api.quitApp).not.toHaveBeenCalled();
    expect(rust.dirty).toBe(true);
  });
});
