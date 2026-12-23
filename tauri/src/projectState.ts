// Settings, projects, edit projects, snapshots, GraXpert and Siderea Viewer in the window (SIDEREA-250). Rust owns the files and the
// rules (`stack-session`, `app_state.rs`); this keeps what the window shows of them and runs the dialogs.

import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { watch } from "vue";
import * as api from "./api";
import { language as currentLanguage, rememberLanguageSetting, resolveLanguage, setLanguage, systemLanguage, t } from "./i18n";
import { TEXTS } from "./logic/texts";
import { baseName, isFileNameAllowed, type Settings } from "./logic/settings";
import { askBeforeQuit, saveBeforeLeaving, saveFrames } from "./frames/lifecycle";
import { askStackBeforeQuit, refuseSwitchWhileStacking } from "./stack/lifecycle";
import { showAppearance } from "./theme";
import { adoptOpened, askDiscard, openEditProject, refreshTranslated, requestQuit, savedViews, setTextSize, state, takeCanvas, takeRestored } from "./state";
import type { WorkflowStepId } from "./logic/workflow";
import { WORKFLOW_STEPS } from "./logic/workflow";

// MARK: Settings

/** Applies what the settings say to the window: appearance, text size, and the switches the views read from `state.settings`. */
export function applySettings(settings: Settings, initial = false): void {
  const before = state.settings;
  state.settings = settings;
  // "Live preview by default" sets the switch when the app starts; a later change of the setting does not move a switch the person made.
  if (initial) state.livePreview = settings.livePreview;
  const language = resolveLanguage(settings.language);
  rememberLanguageSetting(settings.language);
  if (language !== currentLanguage.value) {
    setLanguage(language);
    // Rust has the language already (it saved the setting); what it wrote in the old one is read again.
    if (started) void refreshTranslated();
  }
  state.appearance = settings.appearance;
  showAppearance(settings.appearance);
  if (settings.textSizePercent !== before.textSizePercent || state.textSize !== settings.textSizePercent) setTextSize(settings.textSizePercent);
}

/** Changes some settings: Rust saves them, answers the result and tells the other windows. */
export async function saveSetting(patch: Partial<Settings>): Promise<void> {
  try {
    applySettings(await api.settingsSet(patch));
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

// MARK: Start

export async function refreshRecents(): Promise<void> {
  try {
    state.recents = await api.recentProjects();
  } catch {
    state.recents = [];
  }
}

let started = false;

/** Reads the settings and the projects and follows the events of Rust. Called once, before the window shows its first view; the settings window
 * (`main` false) follows only the settings. */
export async function startApp(main = true): Promise<void> {
  if (started) return;
  started = true;
  try {
    // Rust learns what "System" means before it answers the first text; a change of the system language later is sent again.
    await api.setSystemLanguage(systemLanguage());
    window.addEventListener("languagechange", () => {
      void api.setSystemLanguage(systemLanguage()).then(() => applySettings({ ...state.settings }));
    });
    applySettings(await api.settingsGet(), true);
  } catch {
    // Not running inside Tauri (the interface in a browser): the defaults stay.
  }
  state.home = await api.homeFolder().catch(() => null);
  state.viewerAvailable = await api.viewerAvailable().catch(() => false);
  try {
    await listen<Settings>("settings-changed", (event) => applySettings(event.payload));
    if (main) await listen<api.GraxpertResult>("graxpert-result", (event) => void takeGraxpertResult(event.payload));
    // The close button of the window and Cmd+Q arrive here first (`QuitGate` in Rust).
    if (main) await listen("quit-requested", () => void quitApp());
  } catch {
    // Not running inside Tauri.
  }
  if (!main) return;
  state.project = await api.projectCurrent().catch(() => null);
  await refreshRecents();
  watchWorkspace();
}

/** The start dialog shows while no project is open and no image is: it is where the person decides what to work on. */
export const startVisible = (): boolean => state.startShown && state.project === null && Object.keys(state.windows).length === 0;

// MARK: Projects

/** Closes every image window (the project that owned them is leaving). */
async function closeAllWindows(): Promise<void> {
  for (const id of Object.keys(state.windows)) takeCanvas(await api.closeWindow(id));
}

/** Makes a project the open one: its saved windows come back. */
async function enter(project: api.ProjectInfo): Promise<void> {
  state.project = project;
  const restored = await api.projectRestore();
  if (restored) {
    state.notice = await takeRestored(restored);
    if (restored.activeStep && WORKFLOW_STEPS.some((step) => step.id === restored.activeStep)) state.step = restored.activeStep as WorkflowStepId;
  } else {
    state.notice = TEXTS.project.opened(project.name);
  }
  await refreshRecents();
}

/** Saves the windows of the project the open one leaves, then closes it. A save that fails stops here: the project stays open with its windows. */
async function leaveProject(): Promise<void> {
  if (!state.project) return;
  // A stack that runs holds the project: switching waits until it ends or is cancelled (SIDEREA-259).
  await refuseSwitchWhileStacking();
  // The frames of the project are saved first, without a question; a save that fails keeps the project open (SIDEREA-257).
  await saveBeforeLeaving();
  await api.projectSave(false, savedViews(), state.step);
  await api.projectClose();
  await closeAllWindows();
  state.project = null;
}

export async function newProjectDialog(): Promise<void> {
  const chosen = await save({ title: TEXTS.project.newTitle, defaultPath: "New Project" });
  if (typeof chosen !== "string") return;
  // Asked after the folder was chosen, as in the Swift app: a cancelled panel leaves everything as it is.
  if (!(await askDiscard("leaveProject"))) return;
  await guardedProject(async () => {
    await leaveProject();
    const project = await api.projectNew(chosen, baseName(chosen));
    await enter(project);
  });
}

/** Save Project As… (SIDEREA-273): Rust copies the project into the new folder and the copy becomes the open project; its windows come back
 * from the copy, whose workspace file refers to the copy's own results. A copy that fails leaves the project and its windows as they are. */
export async function saveProjectAsDialog(): Promise<void> {
  const current = state.project;
  if (!current) return;
  const chosen = await save({ title: TEXTS.project.saveAsTitle, defaultPath: current.name });
  if (typeof chosen !== "string") return;
  // Asked after the folder was chosen, like New Project: a cancelled panel leaves everything as it is.
  if (!(await askDiscard("leaveProject"))) return;
  await guardedProject(async () => {
    // A stack that runs holds the project's files: the copy waits until it ends or is cancelled (SIDEREA-259).
    await refuseSwitchWhileStacking();
    // The frames and the windows are saved first, so the copy holds what is on screen; a save that fails keeps the project as it is.
    await saveBeforeLeaving();
    await api.projectSave(false, savedViews(), state.step);
    const copy = await api.projectSaveAs(chosen);
    await closeAllWindows();
    state.project = null;
    await enter(copy);
  });
}

export async function openProjectDialog(): Promise<void> {
  const chosen = await open({ title: TEXTS.project.openTitle, directory: true, multiple: false });
  if (typeof chosen === "string") await openProject(chosen);
}

export async function openProject(folder: string): Promise<void> {
  if (state.project?.path === folder) return;
  if (!(await askDiscard("leaveProject"))) return;
  await guardedProject(async () => {
    await leaveProject();
    await enter(await api.projectOpen(folder));
  });
}

/** The newest recent project that can still be opened. */
export async function continueLastProject(): Promise<void> {
  const last = state.recents.find((entry) => entry.available);
  if (last) await openProject(last.path);
}

export async function forgetRecent(path: string): Promise<void> {
  await api.forgetRecentProject(path).catch(() => undefined);
  await refreshRecents();
}

export async function switchProject(): Promise<void> {
  if (!(await askDiscard("leaveProject"))) return;
  await guardedProject(async () => {
    await leaveProject();
    state.startShown = true;
  });
}

async function guardedProject(work: () => Promise<void>): Promise<void> {
  state.loading = true;
  state.error = null;
  try {
    await work();
  } catch (error) {
    state.error = api.errorText(error);
  } finally {
    state.loading = false;
  }
}

/** Saves the open project's windows: by the person (with a notice) or by the clock after a change. */
export async function saveProject(automatic = false): Promise<void> {
  if (!state.project) return;
  try {
    // Save Project also writes the changes of the Frames step; the automatic save of the windows does not (the bar says "Unsaved changes").
    if (!automatic) await saveFrames();
    const result = await api.projectSave(automatic, savedViews(), state.step);
    if (!automatic && result !== "skipped") state.notice = TEXTS.project.saved;
  } catch (error) {
    if (!automatic) state.notice = api.errorText(error);
  }
}

const AUTOSAVE_DELAY_MS = 2000;

/** A moment after the windows or their history changed, the open project's windows are saved. */
function watchWorkspace(): void {
  let timer: number | undefined;
  watch(
    () => [
      state.project?.path ?? "",
      JSON.stringify(state.canvas),
      Object.values(state.windows).map((window) => `${window.id}:${window.session?.active ?? 0}/${window.session?.history.length ?? 0}`).join(","),
      state.step,
    ],
    () => {
      window.clearTimeout(timer);
      if (!state.project) return;
      timer = window.setTimeout(() => void saveProject(true), AUTOSAVE_DELAY_MS);
    },
  );
}

/** Quit: asks when images have unsaved edits, saves the open project's windows (as the Swift app does) and ends the app. */
export async function quitApp(): Promise<void> {
  // Unsaved frame changes ask first: Save, Don't Save or Cancel (SIDEREA-257).
  // A stack or the queue that is working asks first: Quit cancels it and waits until it has stopped (SIDEREA-259).
  if (!(await askStackBeforeQuit())) return;
  if (state.project && !(await askBeforeQuit())) return;
  return requestQuit(async () => {
    if (state.project) await api.projectSave(false, savedViews(), state.step);
  });
}

/** Open Image from the start dialog: no project is needed, the dialog gives way to the image. */
export async function openImageFromStart(openDialog: () => Promise<void>): Promise<void> {
  await openDialog();
  if (Object.keys(state.windows).length > 0) state.startShown = false;
}

// MARK: Edit projects

export async function openEditProjectDialog(): Promise<void> {
  const chosen = await open({ title: TEXTS.editProject.openTitle, directory: true, multiple: false });
  if (typeof chosen === "string") await openEditProject(chosen);
}

export async function saveEditProjectDialog(): Promise<void> {
  const id = state.activeId;
  if (!id || !state.doc) return;
  const base = state.doc.name.replace(/\.[^.]+$/, "");
  const chosen = await save({ title: TEXTS.editProject.saveTitle, defaultPath: `${base}.sidereaedit`, filters: [{ name: t("Siderea edit project"), extensions: ["sidereaedit"] }] });
  if (typeof chosen !== "string") return;
  const path = chosen.endsWith(".sidereaedit") ? chosen : `${chosen}.sidereaedit`;
  try {
    await api.editProjectSave(id, path);
    state.notice = TEXTS.editProject.saved(baseName(path));
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

// MARK: Snapshots

/** Save Snapshot (`ask` false) writes the copy next to the file without a dialog when Rust says where it may go, and opens it as a new image
 *  window; Save Snapshot As… always asks. */
export async function saveSnapshot(ask: boolean): Promise<void> {
  const id = state.activeId;
  if (!id || !state.doc) return;
  try {
    const plan = await api.snapshotPlan(id);
    if (!ask && plan.silentDirectory !== null) {
      const saved = await api.snapshotSave(id, plan.silentDirectory, plan.name, true);
      state.notice = TEXTS.snapshot.saved(baseName(saved.path));
      if (saved.opened) await adoptOpened(saved.opened);
      return;
    }
    state.snapshotDialog = { id, plan, directory: plan.directory, name: plan.name, openAfter: false, exists: false };
    await refreshSnapshotExists();
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** Whether the file the dialog would write is there already (the dialog warns before it replaces it). */
export async function refreshSnapshotExists(): Promise<void> {
  const dialog = state.snapshotDialog;
  if (!dialog || !isFileNameAllowed(dialog.name)) return;
  dialog.exists = await api.snapshotExists(dialog.directory, dialog.name.trim(), dialog.plan.fileExtension).catch(() => false);
}

export async function chooseSnapshotFolder(): Promise<void> {
  const dialog = state.snapshotDialog;
  if (!dialog) return;
  const chosen = await open({ directory: true, multiple: false, defaultPath: dialog.directory });
  if (typeof chosen === "string") {
    dialog.directory = chosen;
    await refreshSnapshotExists();
  }
}

export async function confirmSnapshot(): Promise<void> {
  const dialog = state.snapshotDialog;
  if (!dialog || !isFileNameAllowed(dialog.name)) return;
  try {
    const saved = await api.snapshotSave(dialog.id, dialog.directory, dialog.name.trim(), dialog.openAfter);
    state.snapshotDialog = null;
    state.notice = TEXTS.snapshot.saved(baseName(saved.path));
    if (saved.opened) await adoptOpened(saved.opened);
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

// MARK: GraXpert and Siderea Viewer

/** Sends the active image to GraXpert; without the program a dialog says where to get it. */
export async function openInGraxpert(): Promise<void> {
  const id = state.activeId;
  if (!id || !state.doc) return;
  try {
    const status = await api.graxpertStatus();
    if (status.path === null) {
      state.graxpertMissing = status.downloadUrl;
      return;
    }
    await api.graxpertSend(id);
    if (!state.waitingForGraxpert.includes(id)) state.waitingForGraxpert.push(id);
    state.notice = TEXTS.graxpert.sent;
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

export async function stopWaitingForGraxpert(): Promise<void> {
  for (const id of state.waitingForGraxpert) await api.graxpertCancel(id).catch(() => undefined);
  state.waitingForGraxpert = [];
  state.notice = TEXTS.graxpert.stopped;
}

async function takeGraxpertResult(result: api.GraxpertResult): Promise<void> {
  state.waitingForGraxpert = state.waitingForGraxpert.filter((id) => id !== result.id);
  if (result.opened) {
    await adoptOpened(result.opened);
    state.notice = TEXTS.graxpert.received;
  } else if (result.error) {
    state.notice = result.error;
  }
}

export async function sendToViewer(): Promise<void> {
  const id = state.activeId;
  if (!id) return;
  try {
    await api.viewerSend(id);
    state.notice = TEXTS.viewer.sent;
  } catch (error) {
    state.notice = api.errorText(error);
  }
}
