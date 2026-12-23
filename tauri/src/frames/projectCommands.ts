// The project commands of the File menu (SIDEREA-274) that work from any step: they prepare the Frames step's state (it may never have been
// shown in this run of the app) and then do what the Frames step's own buttons do. The dialogs they open are mounted once over every step.

import { open } from "@tauri-apps/plugin-dialog";
import { adoptProject as adoptAnalyze, showAll as showAllLights } from "../analyze/state";
import { errorText } from "../api";
import { t } from "../i18n";
import { refresh as refreshStack } from "../stack/state";
import { openFile, showStep, state } from "../state";
import * as api from "./api";
import { clearQuestion } from "./logic/clear";
import { NO_SELECTION } from "./logic/selection";
import type { GroupId } from "./types";
import { addFoldersDialog, addFramesDialog, adoptProject, edit, frames, loadMasters, refresh, removeFrames, selectedUrls, startFrames } from "./state";

/** Makes the Frames step's state follow the open project; false when none is open. */
export async function followProject(): Promise<boolean> {
  const path = state.project?.path ?? null;
  if (path === null) return false;
  adoptProject(path);
  await startFrames();
  await refresh();
  return true;
}

/** New Stack…: the Stack step. */
export function newStack(): void {
  if (state.project) showStep("stack");
}

/** Review Frames…: the Analyze step with every light, not only those a "Review Selected Frames" narrowed it to. */
export function reviewAllFrames(): void {
  const path = state.project?.path ?? null;
  if (path === null) return;
  adoptAnalyze(path);
  showAllLights();
  showStep("analyze");
}

/** Add Frames to Project… / Add Folders to Project…: the files are read in the background; the Frames step shows them arriving. */
export async function addToProject(folders: boolean): Promise<void> {
  if (!(await followProject())) return;
  const chosen = folders ? await addFoldersDialog() : await addFramesDialog();
  if (chosen) showStep("frames");
}

/** Sessions and Calibration…: the matrix over the step that is shown. */
export async function openCalibration(): Promise<void> {
  if (!(await followProject())) return;
  frames.calibrationMark = [];
  frames.calibrationOpen = true;
}

/** Manage Sessions…: the list of sessions over the step that is shown. */
export async function openSessionManager(): Promise<void> {
  if (!(await followProject())) return;
  frames.sessionsOpen = { selected: null };
}

/** Clear Project…: tells what goes, and only the button of the question clears. */
export async function askClearProject(): Promise<void> {
  const project = state.project;
  if (!project) return;
  const question = clearQuestion(project.name, await api.clearSummary());
  frames.confirm = { title: question.title, message: question.message, button: question.button, run: clearProject };
}

async function clearProject(): Promise<void> {
  const path = state.project?.path ?? null;
  try {
    frames.snapshot = await api.clearProject();
    state.notice = t("Project cleared");
  } catch (error) {
    // The project is cleared and saved even when a file could not be deleted: the error says which.
    state.notice = errorText(error);
  }
  // What the steps showed of the frames and their measurements is gone.
  frames.selection = NO_SELECTION;
  adoptAnalyze(null);
  adoptAnalyze(path);
  await refresh();
  await loadMasters();
  await refreshStack();
}

/** Import Master Frames…: finished bias, dark and flat frames into the master library. */
export async function importMasterFrames(): Promise<void> {
  const chosen = await open({ title: t("Import Master Frames…"), multiple: true, directory: false, filters: [{ name: "FITS", extensions: ["fits", "fit", "fts"] }] });
  const paths = Array.isArray(chosen) ? chosen : typeof chosen === "string" ? [chosen] : [];
  if (paths.length === 0) return;
  try {
    const rejected = await api.importMasters(paths);
    if (rejected.length > 0) {
      frames.message = rejected.join("\n");
      state.notice = rejected[0] ?? null;
    }
  } catch (error) {
    frames.message = errorText(error);
    state.notice = errorText(error);
  }
  await loadMasters();
}

/** Show Logs in Finder: the project's `logs` folder. */
export const showLogs = (): Promise<void> => api.showLogs();

// MARK: The Frame menu of the Frames step (SIDEREA-251)

/** Move to a group: the selected frames go there (undo takes them back). */
export async function moveSelectedTo(group: GroupId): Promise<void> {
  const urls = selectedUrls();
  if (urls.length > 0) await edit({ kind: "move", urls, group });
}

/** Exclude from Stack or Include in Stack, whichever the menu item says: all selected frames are left out when they all are in already, else they all are. */
export async function toggleExcludeSelected(): Promise<void> {
  const urls = selectedUrls();
  const facts = frames.selectionFacts;
  if (urls.length > 0 && facts) await edit({ kind: "setExcluded", urls, excluded: !facts.excludesAll });
}

/** Remove from Project: the frames leave the project, never the disk; Undo brings them back. */
export async function removeSelected(): Promise<void> {
  const urls = selectedUrls();
  if (urls.length > 0) await removeFrames(urls);
}

/** Opens a frame as an image window, as if its file had been dropped on the window, and goes to the first step that shows the canvas. */
export async function openFrameAsImage(url: string): Promise<void> {
  await openFile(url);
  if (!state.error) showStep("linear");
}

/** Open as Image on the selected frame. */
export async function openSelectedAsImage(): Promise<void> {
  const [url] = selectedUrls();
  if (selectedUrls().length === 1 && url !== undefined) await openFrameAsImage(url);
}

/** Shows files in the file manager; a failure goes to the message line of the step. */
export async function revealFrames(paths: string[]): Promise<void> {
  try {
    await api.reveal(paths);
  } catch (error) {
    frames.message = errorText(error);
  }
}

/** Show in Finder (Explorer, Files) on the selected frames whose files exist. */
export async function revealSelected(): Promise<void> {
  const existing = frames.selectionFacts?.existing ?? [];
  if (existing.length > 0) await revealFrames(existing);
}
