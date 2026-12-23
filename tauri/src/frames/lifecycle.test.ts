import { beforeEach, describe, expect, it, vi } from "vitest";

// What the app does with the frame changes of the open project when it leaves the project or ends, without Rust: `api` is replaced.
const api = vi.hoisted(() => ({
  snapshot: vi.fn(),
  save: vi.fn(),
}));
vi.mock("./api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("../state", () => ({ state: { project: null, step: "frames", error: null } }));

import { askBeforeQuit, saveBeforeLeaving, saveFrames } from "./lifecycle";
import { frames } from "./state";

const snapshot = (dirty: boolean, importing: [number, number] | null = null) => ({ open: true, name: "M31", dirty, importing });

/** Answers the question as soon as it is asked. */
function answerWith(answer: "save" | "discard" | "cancel"): void {
  const watcher = setInterval(() => {
    if (frames.saveQuestion) {
      clearInterval(watcher);
      frames.saveQuestion.resolve(answer);
    }
  }, 0);
}

beforeEach(() => {
  api.snapshot.mockReset();
  api.save.mockReset();
  frames.saveQuestion = null;
});

describe("quitting", () => {
  it("does not ask without unsaved changes", async () => {
    api.snapshot.mockResolvedValue(snapshot(false));
    expect(await askBeforeQuit()).toBe(true);
    expect(frames.saveQuestion).toBeNull();
    expect(api.save).not.toHaveBeenCalled();
  });

  it("Cancel keeps the app open and saves nothing", async () => {
    api.snapshot.mockResolvedValue(snapshot(true));
    answerWith("cancel");
    expect(await askBeforeQuit()).toBe(false);
    expect(api.save).not.toHaveBeenCalled();
  });

  it("Don't Save quits without writing", async () => {
    api.snapshot.mockResolvedValue(snapshot(true));
    answerWith("discard");
    expect(await askBeforeQuit()).toBe(true);
    expect(api.save).not.toHaveBeenCalled();
  });

  it("Save writes the frames, then quits", async () => {
    api.snapshot.mockResolvedValue(snapshot(true));
    api.save.mockResolvedValue(snapshot(false));
    answerWith("save");
    expect(await askBeforeQuit()).toBe(true);
    expect(api.save).toHaveBeenCalledTimes(1);
  });

  it("a save that fails keeps the app open and says why", async () => {
    api.snapshot.mockResolvedValue(snapshot(true));
    api.save.mockRejectedValue("The disk is full.");
    answerWith("save");
    expect(await askBeforeQuit()).toBe(false);
    expect(frames.message).toBe("The disk is full.");
  });

  it("says when frames are still being added", async () => {
    api.snapshot.mockResolvedValue(snapshot(true, [3, 10]));
    const asked = askBeforeQuit();
    await vi.waitFor(() => expect(frames.saveQuestion?.losesMore).toBe(true));
    frames.saveQuestion?.resolve("cancel");
    expect(await asked).toBe(false);
  });
});

describe("leaving a project", () => {
  it("saves unsaved frame changes first, without a question", async () => {
    api.snapshot.mockResolvedValue(snapshot(true));
    api.save.mockResolvedValue(snapshot(false));
    await saveBeforeLeaving();
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(frames.saveQuestion).toBeNull();
  });

  it("leaves a clean project alone", async () => {
    api.snapshot.mockResolvedValue(snapshot(false));
    await saveBeforeLeaving();
    expect(api.save).not.toHaveBeenCalled();
  });

  it("a failed save stops the leaving", async () => {
    api.snapshot.mockResolvedValue(snapshot(true));
    api.save.mockRejectedValue("No space left.");
    await expect(saveBeforeLeaving()).rejects.toBe("No space left.");
  });

  it("Save Project writes whatever there is", async () => {
    api.save.mockResolvedValue(snapshot(false));
    await saveFrames();
    expect(api.save).toHaveBeenCalledTimes(1);
  });
});
