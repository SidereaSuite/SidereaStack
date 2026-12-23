// The state of the Stack step (SIDEREA-259). Rust holds the project, the run and the queue; this keeps what the window shows of them.
// The run reports by light events (at most five a second); the log, the alignment list and the windows the run opened are fetched when the
// counts moved, and again whenever the window comes back to the front, so a window that was hidden or minimized loses nothing.

import { reactive, watch } from "vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import { errorText, openPath, type OpenedDto } from "../api";
import { adoptOpened, closeWindow, compareWindows, showStep, state as appState } from "../state";
import type { WorkflowStepId } from "../logic/workflow";
import { t } from "../i18n";
import * as api from "./api";
import { announcement, grownLog, needsDetails } from "./logic/run";
import type { Adoption, AlignmentRow, Guard, LogLine, MosaicDto, MosaicEdit, OverviewDto, QueueDto, ResultDto, RunState, SettingsEdit, SkippedRow, VariantEdit, VariantTag, VariantsDto } from "./types";

export const stack = reactive({
  overview: null as OverviewDto | null,
  mosaic: null as MosaicDto | null,
  results: [] as ResultDto[],
  run: null as RunState | null,
  log: [] as LogLine[],
  alignments: [] as AlignmentRow[],
  skipped: [] as SkippedRow[],
  reference: null as string | null,
  /** The names the person typed for the masters this run builds, by slot key. */
  typedNames: {} as Record<string, string>,
  queue: null as QueueDto | null,
  variants: null as VariantsDto | null,
  message: null as string | null,
  /** One sentence for the polite live region: the start and the ends of a run, never the progress. */
  announcement: "",
  followLog: true,
  dialog: null as "queue" | "variants" | null,
  /** The variant "Try as Variant…" made and the cell it came from: the dialog selects and rings them, and drops the variant if nothing was chosen. */
  variantsFocus: null as { variant: string; slot: string } | null,
  /** The variant each open result window shows, by file (`null` for the project's own stack). */
  tags: {} as Record<string, VariantTag | null>,
  /** What "Use This Variant" could not take over, for the alert. */
  adoption: null as Adoption | null,
  /** The result whose "Discard Other Variants" the person is asked about. */
  discardAsk: null as string | null,
  loading: false,
});

let listening = false;
let pulling = false;
let pullAgain = false;
let seen = { runId: 0, log: 0, alignments: 0 };

const fail = (error: unknown): void => {
  stack.message = errorText(error);
};

/** Whether a run holds the project (the settings column is locked then). */
export const isRunning = (): boolean => stack.run?.phase === "running" || stack.run?.phase === "saving";

// MARK: The run

async function adopt(opened: unknown[]): Promise<void> {
  for (const window of opened) {
    const dto = window as OpenedDto;
    await adoptOpened(dto);
    await refreshTag(dto.document.path);
  }
}

/** Fetches what the light events leave out: the new log lines, the lists and the windows the run opened. One request at a time. */
async function pullDetails(): Promise<void> {
  if (pulling) {
    pullAgain = true;
    return;
  }
  pulling = true;
  try {
    do {
      pullAgain = false;
      const runId = seen.runId;
      const details = await api.runDetails(runId === (stack.run?.runId ?? 0) ? stack.log.length : 0);
      const fresh = details.state.runId !== seen.runId;
      stack.log = fresh ? details.log : grownLog(stack.log, details.log, details.state.logCount);
      stack.alignments = details.alignments;
      stack.skipped = details.skipped;
      stack.reference = details.reference;
      stack.run = details.state;
      seen = { runId: details.state.runId, log: stack.log.length, alignments: details.alignments.length };
      await adopt(details.opened);
    } while (pullAgain);
  } catch (error) {
    fail(error);
  } finally {
    pulling = false;
  }
}

function onRun(state: RunState): void {
  const before = stack.run;
  const spoken = announcement(before, state);
  if (spoken) stack.announcement = spoken;
  stack.run = state;
  if (needsDetails(seen, state)) void pullDetails();
  // A run that ended changed the project's results and caches.
  if (before && before.phase !== state.phase && !isRunning()) void refresh();
}

/** Asks Rust for the run as it is now: on start and whenever the window comes back to the front. */
export async function catchUp(): Promise<void> {
  try {
    stack.run = await api.runState();
    await pullDetails();
    stack.queue = await api.queueState();
  } catch (error) {
    fail(error);
  }
}

/** Starts listening for the run and the queue (once; the window keeps listening for as long as it lives, so a result is adopted from any step). */
export async function listenToStack(): Promise<void> {
  if (listening) return;
  listening = true;
  // Every window of an image the strip may have to say something about (a variant's result): its variant is read once.
  watch(
    () => Object.values(appState.windows).map((window) => window?.doc.path ?? ""),
    (paths) => {
      for (const path of paths) if (path && !(path in stack.tags)) void refreshTag(path);
    },
    { immediate: true },
  );
  try {
    await api.onRunEvent(onRun);
    await api.onQueueEvent((queue) => {
      stack.queue = queue;
    });
    await api.onMosaicEvent(() => {
      void api.mosaic().then((mosaic) => {
        stack.mosaic = mosaic;
      }).catch(fail);
    });
  } catch {
    listening = false;
    return;
  }
  const back = (): void => {
    if (document.visibilityState === "visible") void catchUp();
  };
  // Back in front: the badge a stack that ended in the background left on the icon goes (SIDEREA-259).
  window.addEventListener("focus", () => void api.attentionClear().catch(() => undefined));
  document.addEventListener("visibilitychange", back);
  window.addEventListener("focus", back);
  await catchUp();
}

export async function startRun(): Promise<void> {
  stack.message = null;
  try {
    await api.start({ ...stack.typedNames });
    await catchUp();
  } catch (error) {
    fail(error);
  }
}

export async function cancelRun(): Promise<void> {
  try {
    await api.cancel();
  } catch (error) {
    fail(error);
  }
}

export async function saveRejectionMap(index: number, suggestedName: string): Promise<void> {
  const chosen = await save({ title: suggestedName, defaultPath: `${suggestedName}.fits` });
  if (typeof chosen !== "string") return;
  try {
    await api.saveRejectionMap(index, chosen);
  } catch (error) {
    fail(error);
  }
}

// MARK: The project

/** The number of the latest read of the project: an older read that ends later must not overwrite what a newer one found. */
let reads = 0;

/** Reads the overview, the mosaic section and the results of the open project. */
export async function refresh(): Promise<void> {
  const mine = ++reads;
  try {
    const snapshot = await api.snapshot();
    if (mine !== reads) return;
    stack.overview = snapshot.overview;
    stack.mosaic = snapshot.mosaic;
    stack.results = snapshot.results;
  } catch (error) {
    if (mine !== reads) return;
    stack.overview = null;
    stack.mosaic = null;
    stack.results = [];
    fail(error);
  }
}

/** What the Stack step does when it opens: read the project and listen to the run. The overview does not wait for the run's state: the
 * step shows what the project holds even when listening or the first answer of the run is slow, or fails. */
export async function enterStack(): Promise<void> {
  const read = refresh();
  await listenToStack();
  await read;
  await catchUp();
}

/** "Next: …" on the Stack step. With no image open (the run opened none, or it was closed) the newest result opens first, as a click on it in
 * the results list would, so the next step has the stack to work on. */
export async function continueFromStack(step: WorkflowStepId): Promise<void> {
  if (!appState.doc) {
    if (stack.results.length === 0) await refresh();
    const newest = stack.results[0];
    if (newest) await openResult(newest.path);
  }
  showStep(step);
}

export async function change(edit: SettingsEdit): Promise<void> {
  try {
    await api.edit(edit);
  } catch (error) {
    fail(error);
  }
  await refresh();
}

export async function changeMosaic(edit: MosaicEdit): Promise<void> {
  try {
    await api.editMosaic(edit);
  } catch (error) {
    fail(error);
  }
  await refresh();
}

export async function solveTileAgain(tile: string): Promise<void> {
  try {
    await api.solveTile(tile);
  } catch (error) {
    fail(error);
  }
  await refresh();
}

export async function clearCache(): Promise<void> {
  try {
    await api.clearCache();
  } catch (error) {
    fail(error);
  }
  await refresh();
}

// MARK: Results

/** The window that shows the file `path`, if one is open. */
function windowOf(path: string): string | null {
  return Object.values(appState.windows).find((window) => window?.doc.path === path)?.id ?? null;
}

/** Opens a result as a window of its own (the one that shows it already is reused) and returns the window's id. */
async function showResult(path: string): Promise<string | null> {
  const existing = windowOf(path);
  if (existing) return existing;
  const opened = await openPath(path);
  await adoptOpened(opened);
  await refreshTag(path);
  return opened.id;
}

export async function openResult(path: string): Promise<void> {
  try {
    await showResult(path);
  } catch (error) {
    fail(error);
  }
}

/** The results of the run that made `path` for the same filter, the project's and its variants', side by side as a compare group. */
export async function openComparison(path: string): Promise<void> {
  try {
    const paths = await api.resultsOfRun(path);
    if (paths.length < 2) {
      stack.message = t("This result has no variants to compare it with.");
      return;
    }
    const ids: string[] = [];
    for (const file of paths) {
      const id = await showResult(file);
      if (id) ids.push(id);
    }
    await compareWindows(ids);
  } catch (error) {
    fail(error);
  }
}

/** Reads which variant the window of `path` shows (the strip of the window needs it). */
export async function refreshTag(path: string): Promise<void> {
  try {
    stack.tags[path] = await api.variantTag(path);
  } catch {
    stack.tags[path] = null;
  }
}

async function refreshTags(): Promise<void> {
  await Promise.all(Object.keys(stack.tags).map((path) => refreshTag(path)));
}

/** "Use This Variant": its calibration becomes the project's; what the project could not take over is told in an alert. */
export async function useVariant(id: string): Promise<void> {
  try {
    const adoption = await api.useVariant(id);
    if (adoption.unadopted.length > 0 || adoption.excluded.length > 0 || adoption.unadoptedSessions.length > 0) stack.adoption = adoption;
  } catch (error) {
    fail(error);
    appState.notice = stack.message;
  }
  await refreshTags();
  await refresh();
}

/** "Discard Other Variants", after the person said yes: the results go and their windows close. */
export async function discardOtherVariants(path: string): Promise<void> {
  stack.discardAsk = null;
  try {
    const gone = new Set(await api.discardOtherVariants(path));
    for (const window of Object.values(appState.windows)) {
      if (window && gone.has(window.doc.path)) await closeWindow(window.id);
    }
    for (const file of gone) delete stack.tags[file];
  } catch (error) {
    fail(error);
    appState.notice = stack.message;
  }
  await refreshTags();
  await refresh();
}

/** "Try as Variant…" on a cell of the calibration matrix: a new variant, which the dialog opens on with that cell marked. */
export async function tryAsVariant(session: string, column: string): Promise<void> {
  try {
    const tried = await api.tryVariant(session, column);
    stack.variantsFocus = { variant: tried.id, slot: tried.slot };
    showStep("stack");
    await loadVariants();
    stack.dialog = "variants";
  } catch (error) {
    appState.notice = errorText(error);
  }
}

export async function deleteResult(path: string): Promise<void> {
  try {
    await api.deleteResult(path);
  } catch (error) {
    fail(error);
  }
  await refresh();
}

// MARK: Variants

export async function loadVariants(): Promise<void> {
  try {
    stack.variants = await api.variants();
  } catch (error) {
    fail(error);
  }
}

export async function changeVariants(edit: VariantEdit): Promise<void> {
  try {
    await api.editVariants(edit);
  } catch (error) {
    fail(error);
  }
  await loadVariants();
  await refresh();
}

/** Stack Variants… of the Stack menu: the dialog over any step, with the project's variants. */
export async function showVariants(): Promise<void> {
  await loadVariants();
  stack.dialog = "variants";
}

// MARK: Queue

export async function refreshQueue(): Promise<void> {
  try {
    stack.queue = await api.queueState();
  } catch (error) {
    fail(error);
  }
}

function told(problems: string[]): void {
  if (problems.length > 0) stack.message = problems.join(" ");
}

/** Shows the queue (File ▸ Stack Queue, Window ▸ Stack Queue): a dialog over any step. */
export async function showQueue(): Promise<void> {
  await refreshQueue();
  stack.dialog = "queue";
}

/** Project folders dropped on the queue dialog join the queue; what is no project is told. */
export async function addDroppedToQueue(paths: string[]): Promise<void> {
  try {
    told(await api.queueAdd(paths));
  } catch (error) {
    fail(error);
  }
  await refreshQueue();
}

export async function addFoldersToQueue(): Promise<void> {
  const chosen = await open({ directory: true, multiple: true });
  const folders = Array.isArray(chosen) ? chosen : typeof chosen === "string" ? [chosen] : [];
  if (folders.length === 0) return;
  try {
    told(await api.queueAdd(folders));
  } catch (error) {
    fail(error);
  }
  await refreshQueue();
}

export async function addOpenProjectToQueue(): Promise<void> {
  try {
    told(await api.queueAddOpenProject());
  } catch (error) {
    fail(error);
  }
  await refreshQueue();
}

/** Runs a command of the queue and reads the queue again (the events carry it too; this keeps a test or a lost event from leaving it stale). */
export async function queueCommand(run: () => Promise<void>): Promise<void> {
  try {
    await run();
  } catch (error) {
    fail(error);
  }
  await refreshQueue();
}

// MARK: Leaving

export const guard = (): Promise<Guard> => api.guard();
