import { beforeEach, describe, expect, it, vi } from "vitest";

// The window's side of SIDEREA-250 without a window: Rust (`api`), the dialogs and the theme are replaced, so what is tested is what the
// functions decide — when a snapshot asks and when it does not, what is refused, and what the answers of Rust change in the state.
const api = vi.hoisted(() => ({
  errorText: (error: unknown) => String(error),
  snapshotPlan: vi.fn(),
  snapshotSave: vi.fn(),
  snapshotExists: vi.fn(),
  graxpertStatus: vi.fn(),
  graxpertSend: vi.fn(),
  graxpertCancel: vi.fn(() => Promise.resolve()),
  settingsSet: vi.fn(),
  sessionState: vi.fn(),
  setMinimumSize: vi.fn(() => Promise.resolve()),
  projectSave: vi.fn(),
  projectClose: vi.fn(),
  closeWindow: vi.fn(),
  projectNew: vi.fn(),
  projectRestore: vi.fn(),
  recentProjects: vi.fn(),
  editProjectSave: vi.fn(),
  unsavedWindows: vi.fn(),
  quitApp: vi.fn(() => Promise.resolve()),
  removeDesktop: vi.fn(),
  openSession: vi.fn(),
  projectOpen: vi.fn(),
  projectSaveAs: vi.fn(),
}));
vi.mock("./api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getName: vi.fn(), getVersion: vi.fn() }));
// The Frames step has its own tests (`frames/lifecycle.test.ts`); here it has nothing unsaved.
vi.mock("./frames/lifecycle", () => ({ askBeforeQuit: () => Promise.resolve(true), saveBeforeLeaving: () => Promise.resolve(), saveFrames: () => Promise.resolve() }));
vi.mock("./theme", () => ({ showAppearance: vi.fn(), showTextSize: vi.fn(), startTheme: vi.fn(), storedTextSize: () => 100 }));

import { save } from "@tauri-apps/plugin-dialog";
import { DEFAULT_SETTINGS } from "./logic/settings";
import { applySettings, confirmSnapshot, newProjectDialog, openInGraxpert, openProject, quitApp, saveProject, saveProjectAsDialog, saveSnapshot, startVisible, stopWaitingForGraxpert, switchProject } from "./projectState";
import { answerQuestion, closeWindow, confirmRemoveDesktop, openSession, requestRemoveDesktop, state } from "./state";

const document = { generation: 1, name: "m31.fits", path: "/sky/m31.fits", width: 10, height: 10, channels: 1, readMs: 0, stretchMs: 0, pyramidMs: 0, autoStretch: false, linkedChannels: true, fields: [] };
const canvas = { desktops: [{ windows: [{ id: "w1", isMinimized: false, state: "normal" }], activeId: "w1" }], activeIndex: 0, labels: [""], canAdd: true };

beforeEach(() => {
  vi.clearAllMocks();
  state.windows = { w1: { id: "w1", doc: document, box: { w: 0, h: 0 } } } as never;
  state.canvas = canvas as never;
  state.snapshotDialog = null;
  state.graxpertMissing = null;
  state.waitingForGraxpert = [];
  state.notice = null;
  state.project = null;
  state.settings = { ...DEFAULT_SETTINGS };
  state.question = null;
  state.desktopRemoval = null;
  state.error = null;
  api.unsavedWindows.mockResolvedValue([]);
});

/** Waits until a question is open, answers it, and gives the promise of the thing that asked. */
async function answer(discard: boolean, asked: Promise<unknown>): Promise<void> {
  await vi.waitFor(() => expect(state.question).not.toBeNull());
  answerQuestion(discard);
  await asked;
}

describe("Save Snapshot", () => {
  it("writes the copy without a dialog when Rust names a folder for it, and opens it as a new image window", async () => {
    const copy = { ...document, generation: 2, name: "m31_v01.fits", path: "/sky/m31_v01.fits" };
    const copyCanvas = { ...canvas, desktops: [{ windows: [{ id: "w1", isMinimized: false, state: "normal" }, { id: "w2", isMinimized: false, state: "normal" }], activeId: "w2" }] };
    api.snapshotPlan.mockResolvedValue({ silentDirectory: "/sky", directory: "/sky", name: "m31_v01", fileExtension: "fits" });
    api.snapshotSave.mockResolvedValue({ path: "/sky/m31_v01.fits", opened: { id: "w2", document: copy, canvas: copyCanvas } });
    api.sessionState.mockResolvedValue(null);
    vi.stubGlobal("window", { devicePixelRatio: 1 });
    await saveSnapshot(false);
    vi.unstubAllGlobals();
    expect(api.snapshotSave).toHaveBeenCalledWith("w1", "/sky", "m31_v01", true);
    expect(state.snapshotDialog).toBeNull();
    expect(state.notice).toBe("Saved snapshot m31_v01.fits");
    expect(state.windows.w2?.doc.path).toBe("/sky/m31_v01.fits");
    expect(state.activeId).toBe("w2");
  });

  it("asks when Rust has no folder for it, and when the person chose Save Snapshot As", async () => {
    api.snapshotPlan.mockResolvedValue({ silentDirectory: null, directory: "/docs", name: "Stack_v01", fileExtension: "tif" });
    api.snapshotExists.mockResolvedValue(true);
    await saveSnapshot(false);
    expect(api.snapshotSave).not.toHaveBeenCalled();
    expect(state.snapshotDialog).toMatchObject({ directory: "/docs", name: "Stack_v01", openAfter: false, exists: true });

    state.snapshotDialog = null;
    api.snapshotPlan.mockResolvedValue({ silentDirectory: "/sky", directory: "/sky", name: "m31_v01", fileExtension: "fits" });
    await saveSnapshot(true);
    expect(state.snapshotDialog).not.toBeNull();
  });

  it("refuses a name a file cannot have and writes nothing", async () => {
    api.snapshotPlan.mockResolvedValue({ silentDirectory: null, directory: "/docs", name: "ok", fileExtension: "tif" });
    api.snapshotExists.mockResolvedValue(false);
    await saveSnapshot(true);
    state.snapshotDialog!.name = "a/b";
    await confirmSnapshot();
    expect(api.snapshotSave).not.toHaveBeenCalled();
    expect(state.snapshotDialog).not.toBeNull();
  });

  it("closes the dialog after the copy is written", async () => {
    api.snapshotPlan.mockResolvedValue({ silentDirectory: null, directory: "/docs", name: "ok", fileExtension: "tif" });
    api.snapshotExists.mockResolvedValue(false);
    api.snapshotSave.mockResolvedValue({ path: "/docs/ok.tif", opened: null });
    await saveSnapshot(true);
    state.snapshotDialog!.name = " final ";
    await confirmSnapshot();
    expect(api.snapshotSave).toHaveBeenCalledWith("w1", "/docs", "final", false);
    expect(state.snapshotDialog).toBeNull();
  });
});

describe("GraXpert", () => {
  it("names where to get the program when it was not found, and sends nothing", async () => {
    api.graxpertStatus.mockResolvedValue({ path: null, downloadUrl: "https://graxpert.com" });
    await openInGraxpert();
    expect(state.graxpertMissing).toBe("https://graxpert.com");
    expect(api.graxpertSend).not.toHaveBeenCalled();
  });

  it("sends the image and waits for the answer, which stopping cancels", async () => {
    api.graxpertStatus.mockResolvedValue({ path: "/Applications/GraXpert.app", downloadUrl: "https://graxpert.com" });
    api.graxpertSend.mockResolvedValue(undefined);
    await openInGraxpert();
    expect(api.graxpertSend).toHaveBeenCalledWith("w1");
    expect(state.waitingForGraxpert).toEqual(["w1"]);
    await stopWaitingForGraxpert();
    expect(api.graxpertCancel).toHaveBeenCalledWith("w1");
    expect(state.waitingForGraxpert).toEqual([]);
  });
});

describe("the project", () => {
  it("shows the start dialog while no project and no image is open", () => {
    state.startShown = true;
    state.windows = {};
    expect(startVisible()).toBe(true);
    state.project = { path: "/p", name: "P" };
    expect(startVisible()).toBe(false);
    state.project = null;
    state.windows = { w1: { id: "w1", doc: document } } as never;
    expect(startVisible()).toBe(false);
  });

  it("saves a project's windows only while one is open, and says so when the person asked", async () => {
    api.projectSave.mockResolvedValue("written");
    await saveProject(false);
    expect(api.projectSave).not.toHaveBeenCalled();
    state.project = { path: "/p", name: "P" };
    await saveProject(false);
    expect(state.notice).toBe("Project saved");
    state.notice = null;
    await saveProject(true);
    expect(state.notice).toBeNull();
  });

  it("makes nothing of a cancelled New Project dialog", async () => {
    vi.mocked(save).mockResolvedValue(null);
    await newProjectDialog();
    expect(api.projectNew).not.toHaveBeenCalled();
  });
});

describe("settings", () => {
  it("are applied to the state, the appearance of it included", () => {
    applySettings({ ...DEFAULT_SETTINGS, appearance: "redlight", showResourceUsage: false, textSizePercent: 130 });
    expect(state.settings.showResourceUsage).toBe(false);
    expect(state.appearance).toBe("redlight");
    expect(state.textSize).toBe(130);
  });
});

// MARK: Questions before edits are discarded

describe("closing a window", () => {
  it("asks when its image has unsaved edits and closes it only after the person chose to discard them", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    api.closeWindow.mockResolvedValue(canvas);
    const asked = closeWindow("w1");
    await vi.waitFor(() => expect(state.question?.kind).toBe("closeWindow"));
    expect(api.closeWindow).not.toHaveBeenCalled();
    answerQuestion(true);
    await asked;
    expect(api.closeWindow).toHaveBeenCalledWith("w1");
  });

  it("keeps the window when the question is cancelled", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    await answer(false, closeWindow("w1"));
    expect(api.closeWindow).not.toHaveBeenCalled();
  });

  it("closes without a question when the unsaved edits belong to another window or there are none", async () => {
    api.closeWindow.mockResolvedValue(canvas);
    api.unsavedWindows.mockResolvedValue(["other"]);
    await closeWindow("w1");
    expect(state.question).toBeNull();
    expect(api.closeWindow).toHaveBeenCalledWith("w1");
  });
});

describe("replacing the windows by a session", () => {
  it("asks first and opens nothing when the question is cancelled", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    await answer(false, openSession("/s.sidereasession"));
    expect(state.question).toBeNull();
    expect(api.openSession).not.toHaveBeenCalled();
  });
});

describe("leaving a project", () => {
  beforeEach(() => {
    state.project = { path: "/p", name: "P" };
    api.projectSave.mockResolvedValue("written");
    api.projectClose.mockResolvedValue(undefined);
    api.closeWindow.mockResolvedValue(canvas);
  });

  it("asks before another project replaces the images, and changes nothing when cancelled", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    await answer(false, openProject("/q"));
    expect(api.projectSave).not.toHaveBeenCalled();
    expect(api.projectClose).not.toHaveBeenCalled();
    expect(state.project).toEqual({ path: "/p", name: "P" });
  });

  it("asks New Project only after the folder was chosen", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    vi.mocked(save).mockResolvedValue(null);
    await newProjectDialog();
    expect(api.unsavedWindows).not.toHaveBeenCalled();
    vi.mocked(save).mockResolvedValue("/q/New");
    await answer(false, newProjectDialog());
    expect(api.projectNew).not.toHaveBeenCalled();
  });

  it("asks Switch Project too, and does not ask without unsaved edits", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    await answer(false, switchProject());
    expect(api.projectClose).not.toHaveBeenCalled();
    api.unsavedWindows.mockResolvedValue([]);
    await switchProject();
    expect(api.projectClose).toHaveBeenCalled();
    expect(state.project).toBeNull();
  });

  it("stops the switch and keeps the windows when saving the project fails", async () => {
    api.projectSave.mockRejectedValue("The workspace could not be written.");
    api.projectOpen.mockResolvedValue({ path: "/q", name: "Q" });
    await openProject("/q");
    expect(api.projectClose).not.toHaveBeenCalled();
    expect(api.closeWindow).not.toHaveBeenCalled();
    expect(api.projectOpen).not.toHaveBeenCalled();
    expect(state.project).toEqual({ path: "/p", name: "P" });
    expect(Object.keys(state.windows)).toEqual(["w1"]);
    expect(state.error).toBe("The workspace could not be written.");
  });
});

describe("Save Project As…", () => {
  const copy = { path: "/q/P copy", name: "P copy" };
  beforeEach(() => {
    state.project = { path: "/p", name: "P" };
    api.projectSave.mockResolvedValue("written");
    api.projectClose.mockResolvedValue(undefined);
    api.closeWindow.mockResolvedValue({ ...canvas, desktops: [{ windows: [], activeId: null }] });
    api.projectSaveAs.mockResolvedValue(copy);
    api.projectRestore.mockResolvedValue(null);
    api.recentProjects.mockResolvedValue([]);
    vi.mocked(save).mockResolvedValue("/q/P copy");
  });

  it("saves the windows first, copies the project and opens the copy", async () => {
    await saveProjectAsDialog();
    expect(api.projectSave).toHaveBeenCalledTimes(1);
    expect(api.projectSaveAs).toHaveBeenCalledWith("/q/P copy");
    expect(api.projectSave.mock.invocationCallOrder[0]).toBeLessThan(api.projectSaveAs.mock.invocationCallOrder[0]);
    // The windows of the original are closed and come back from the copy, which is not the project Rust closed and opened again.
    expect(api.closeWindow).toHaveBeenCalledWith("w1");
    expect(api.projectRestore).toHaveBeenCalled();
    expect(api.projectClose).not.toHaveBeenCalled();
    expect(api.projectOpen).not.toHaveBeenCalled();
    expect(state.project).toEqual(copy);
    // The wording follows the language an earlier test left set.
    expect(state.notice).toContain("P copy");
  });

  it("does nothing without an open project or when the panel is cancelled", async () => {
    vi.mocked(save).mockResolvedValue(null);
    await saveProjectAsDialog();
    state.project = null;
    vi.mocked(save).mockResolvedValue("/q/P copy");
    await saveProjectAsDialog();
    expect(api.projectSaveAs).not.toHaveBeenCalled();
    expect(api.projectSave).not.toHaveBeenCalled();
    expect(api.unsavedWindows).not.toHaveBeenCalled();
  });

  it("asks about unsaved edits after the folder was chosen and copies nothing when cancelled", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    await answer(false, saveProjectAsDialog());
    expect(api.projectSave).not.toHaveBeenCalled();
    expect(api.projectSaveAs).not.toHaveBeenCalled();
    expect(state.project).toEqual({ path: "/p", name: "P" });
  });

  it("keeps the project, its windows and the error text when the copy fails", async () => {
    api.projectSaveAs.mockRejectedValue("The folder is not empty. Choose a new folder for the copy of the project.");
    await saveProjectAsDialog();
    expect(state.error).toBe("The folder is not empty. Choose a new folder for the copy of the project.");
    expect(api.closeWindow).not.toHaveBeenCalled();
    expect(Object.keys(state.windows)).toEqual(["w1"]);
    expect(state.project).toEqual({ path: "/p", name: "P" });
  });

  it("does not copy when saving the windows fails", async () => {
    api.projectSave.mockRejectedValue("The workspace could not be written.");
    await saveProjectAsDialog();
    expect(api.projectSaveAs).not.toHaveBeenCalled();
    expect(state.error).toBe("The workspace could not be written.");
    expect(state.project).toEqual({ path: "/p", name: "P" });
  });
});

describe("removing a desktop", () => {
  const withWindows = { ...canvas, labels: ["", "Lights", ""], removalTargets: [1, 0, 0], desktops: [
    { windows: [{ id: "w1" }], activeId: "w1" }, { windows: [{ id: "w2" }, { id: "w3" }], activeId: "w2" }, { windows: [], activeId: null },
  ] };

  it("removes an empty desktop without a question", async () => {
    state.canvas = withWindows as never;
    api.removeDesktop.mockResolvedValue(withWindows);
    await requestRemoveDesktop(2);
    expect(state.desktopRemoval).toBeNull();
    expect(api.removeDesktop).toHaveBeenCalledWith(2, null);
  });

  it("asks where the images go, counts the unsaved ones, and removes with the choice", async () => {
    state.canvas = withWindows as never;
    api.unsavedWindows.mockResolvedValue(["w2", "w1"]);
    api.removeDesktop.mockResolvedValue(withWindows);
    await requestRemoveDesktop(1);
    expect(state.desktopRemoval).toMatchObject({ index: 1, count: 2, unsaved: 1, choice: 0, targets: [0, 2] });
    expect(api.removeDesktop).not.toHaveBeenCalled();
    state.desktopRemoval!.choice = null;
    await confirmRemoveDesktop();
    expect(api.removeDesktop).toHaveBeenCalledWith(1, null);
    expect(state.desktopRemoval).toBeNull();
  });
});

describe("quitting", () => {
  it("ends the app at once when nothing is unsaved, after saving the open project's windows", async () => {
    state.project = { path: "/p", name: "P" };
    api.projectSave.mockResolvedValue("written");
    await quitApp();
    expect(api.projectSave).toHaveBeenCalled();
    expect(api.quitApp).toHaveBeenCalledOnce();
  });

  it("asks when images have unsaved edits and keeps the app when cancelled", async () => {
    api.unsavedWindows.mockResolvedValue(["w1"]);
    await answer(false, quitApp());
    expect(api.quitApp).not.toHaveBeenCalled();
  });

  it("quits after the person chose to discard, even when the project's windows cannot be saved", async () => {
    state.project = { path: "/p", name: "P" };
    api.unsavedWindows.mockResolvedValue(["w1"]);
    api.projectSave.mockRejectedValue("disk full");
    await answer(true, quitApp());
    expect(api.quitApp).toHaveBeenCalledOnce();
  });
});
