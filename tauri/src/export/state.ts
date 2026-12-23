// The state of the Export step (SIDEREA-259). Rust holds the options, the overlay and the image; this holds what the window itself decides:
// the name, the destination folder, the question before a file is replaced and what the last export wrote.

import { reactive } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import * as api from "./api";
import { errorText } from "../api";
import { t } from "../i18n";
import type { Conflict, Layout, Options, OverlayAnswer, Overview, Overlay, Placement, PresetAction, ReportLevel, ReportOverview } from "./types";

export const exportStep = reactive({
  options: null as Options | null,
  overview: null as Overview | null,
  overlay: null as OverlayAnswer | null,
  /** The block that is outlined on the preview and edited in the list. */
  selectedBlock: null as string | null,
  /** Where the blocks lay on the last picture the preview drew, and where their placements were then (what has moved since is outlined at once). */
  layout: null as Layout | null,
  previewPlacements: {} as Record<string, Placement>,
  name: "",
  /** The name was typed by the person; until then it follows the image's title. */
  nameTouched: false,
  /** A folder the person chose; null is the project's export folder (or none without a project). */
  folder: null as string | null,
  projectFolder: null as string | null,
  busy: false,
  message: null as string | null,
  /** The file of the last export, for "Show in Finder". */
  last: null as string | null,
  /** The file exists: the question before it is replaced. */
  question: null as { path: string; fileName: string } | null,
  announcement: "",
  report: null as ReportOverview | null,
  reportChoice: null as string | null,
  reportLevel: "overview" as ReportLevel,
  reportWritten: null as { pdf: string; csv: string } | null,
});

const fail = (error: unknown): void => {
  exportStep.message = errorText(error);
};

/** The folder the file goes to: the chosen one, else the export folder of the open project. */
export function destination(): string | null {
  if (exportStep.folder) return exportStep.folder;
  return exportStep.projectFolder ? `${exportStep.projectFolder.replace(/[\\/]+$/, "")}/export` : null;
}

export async function startExport(projectFolder: string | null): Promise<void> {
  exportStep.projectFolder = projectFolder;
  try {
    exportStep.options = await api.options();
    exportStep.overlay = await api.overlay();
    await refreshOverview();
    exportStep.report = projectFolder ? await api.reportOverview(exportStep.reportChoice) : null;
    exportStep.reportChoice = exportStep.report?.chosen ?? null;
  } catch (error) {
    fail(error);
  }
}

export async function refreshOverview(): Promise<void> {
  if (!exportStep.options) return;
  exportStep.overview = await api.overview(exportStep.options);
  if (!exportStep.nameTouched) exportStep.name = exportStep.overview.defaultName;
}

/** Takes new options: Rust remembers them and the estimate follows. */
export async function setOptions(options: Options): Promise<void> {
  exportStep.options = options;
  try {
    await api.setOptions(options);
    await refreshOverview();
  } catch (error) {
    fail(error);
  }
}

export async function choosePreset(name: "share" | "archive" | "print"): Promise<void> {
  const options = await api.presetOptions(name).catch(fail);
  if (options) await setOptions(options);
}

export async function chooseFormat(format: Options["format"]): Promise<void> {
  if (!exportStep.options) return;
  await setOptions(await api.changeFormat(exportStep.options, format));
}

export async function chooseFolder(): Promise<void> {
  const folder = await open({ title: t("Choose Folder…"), directory: true, multiple: false });
  if (typeof folder === "string") exportStep.folder = folder;
}

/** Writes the file. A file that is there asks first; `conflict` is the answer. */
export async function runExport(conflict: Conflict | null = null): Promise<void> {
  const folder = destination();
  if (!exportStep.options) return;
  if (!folder) {
    await chooseFolder();
    if (!exportStep.folder) return;
    return runExport(conflict);
  }
  exportStep.busy = true;
  exportStep.message = null;
  try {
    const written = await api.write(exportStep.options, exportStep.name, destination() as string, conflict);
    if (written.kind === "exists") {
      const fileName = written.path.split(/[\\/]/).pop() ?? written.path;
      exportStep.question = { path: written.path, fileName };
    } else {
      exportStep.question = null;
      exportStep.last = written.path;
      exportStep.announcement = t("This image has been exported.");
    }
  } catch (error) {
    fail(error);
  } finally {
    exportStep.busy = false;
  }
}

export const answerQuestion = (conflict: Conflict | null): Promise<void> => {
  exportStep.question = null;
  return conflict ? runExport(conflict) : Promise.resolve();
};

// MARK: Overlay

async function overlayChanged(action: Promise<OverlayAnswer>): Promise<void> {
  try {
    exportStep.overlay = await action;
    await refreshOverview();
  } catch (error) {
    fail(error);
  }
}
let pushing = false;
const queue: { waiting: Overlay | null } = { waiting: null };

/**
 * Sends an overlay that is being dragged: the window shows it at once, Rust gets the latest one when it is free again, so a fast drag
 * never queues up requests and the answer of an old one never puts the block back.
 */
export async function pushOverlay(overlay: Overlay): Promise<void> {
  if (exportStep.overlay) exportStep.overlay = { ...exportStep.overlay, overlay };
  if (pushing) {
    queue.waiting = overlay;
    return;
  }
  pushing = true;
  let next: Overlay | null = overlay;
  try {
    while (next) {
      queue.waiting = null;
      const answer = await api.setOverlay(next);
      if (!queue.waiting) exportStep.overlay = answer;
      next = queue.waiting;
    }
    await refreshOverview();
  } catch (error) {
    fail(error);
  } finally {
    pushing = false;
  }
}

export const setOverlayEnabled = (enabled: boolean): Promise<void> => overlayChanged(api.setEnabled(enabled));
export const setOverlay = (overlay: Overlay): Promise<void> => overlayChanged(api.setOverlay(overlay));
export const presetAction = (action: PresetAction): Promise<void> => overlayChanged(api.preset(action));

// MARK: Report

export async function chooseReport(path: string | null): Promise<void> {
  exportStep.reportChoice = path;
  exportStep.reportWritten = null;
}

export async function writeReport(): Promise<void> {
  const folder = destination();
  const result = exportStep.reportChoice;
  if (!folder || !result) return;
  exportStep.busy = true;
  exportStep.message = null;
  try {
    const written = await api.reportWrite(result, exportStep.reportLevel, folder);
    exportStep.reportWritten = written;
    if (!written) exportStep.message = t("This stack has no frame report.");
  } catch (error) {
    fail(error);
  } finally {
    exportStep.busy = false;
  }
}
