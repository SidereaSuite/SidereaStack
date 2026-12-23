// The state of the Frames step (SIDEREA-257). Rust keeps the project and answers what the window asks for; this holds what the window itself
// decides: the table's question, the selection, the page, the preview and the dialogs that are open.

import { reactive, ref } from "vue";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import * as api from "./api";
import { errorText } from "../api";
import { t } from "../i18n";
import { emptyRequest, pickGroup, pickSession, pruneFilter, sameRequest, showAll, toggleSort } from "./logic/request";
import { NO_SELECTION, click, contextClick, move, ordered, prune, selectAll, type Modifiers, type Selection } from "./logic/selection";
import type { SaveAnswer } from "./logic/lifecycle";
import { missingPages } from "./logic/virtual";
import { selectionFacts, type SelectionFacts } from "./logic/selectionMenu";
import type { FrameMenu, FrameRow, FramesEvent, FramesSnapshot, GroupId, Library, MastersList, SortKey, TableAnswer, TableRequest } from "./types";

export const PAGE_SIZE = 100;

export type FramesPage = "frames" | "projectMasters" | "masterLibrary";
export type Placement = "left" | "right" | "top" | "bottom";
export const PLACEMENTS: readonly Placement[] = ["left", "right", "top", "bottom"];

const CLOSED: FramesSnapshot = {
  open: false,
  name: "",
  dirty: false,
  canUndo: false,
  canRedo: false,
  undoName: null,
  redoName: null,
  undoNames: [],
  revision: 0,
  summary: "",
  total: 0,
  missingCount: 0,
  hasLights: false,
  relinkNote: null,
  importing: null,
  sidebar: { sessions: [], groups: [], total: 0 },
  timeZone: "UTC",
  mosaic: false,
};

function storedPlacement(): Placement {
  try {
    const stored = localStorage.getItem("framesPreviewPlacement");
    return PLACEMENTS.find((placement) => placement === stored) ?? "bottom";
  } catch {
    return "bottom";
  }
}

export const frames = reactive({
  snapshot: CLOSED as FramesSnapshot,
  request: emptyRequest() as TableRequest,
  table: null as TableAnswer | null,
  /** The urls of the table in its order, for ranges, select all and the arrow keys. */
  urls: [] as string[],
  selection: NO_SELECTION as Selection,
  page: "frames" as FramesPage,
  previewPlacement: storedPlacement(),
  autoStretch: true,
  /** The text of an import that rejected files, or of a command that failed. */
  message: null as string | null,
  /** A change of the table is on its way. */
  loading: false,
  /** The dialogs. */
  newSession: null as { urls: string[] } | null,
  renameSession: null as { id: string; name: string; placeholder: string; canBeEmpty: boolean } | null,
  calibrationOpen: false,
  /** The cells (session, column) the matrix opens with marked. */
  calibrationMark: [] as [string, string][],
  sessionsOpen: null as { selected: string | null } | null,
  validity: null as { id: string; project: boolean; name: string; from: string | null; until: string | null } | null,
  confirm: null as { title: string; message: string; button: string; run: () => Promise<void> } | null,
  saveQuestion: null as { resolve: (answer: SaveAnswer) => void; name: string; losesMore: boolean } | null,
  transferQuestion: null as { folder: string; resolve: (answer: "move" | "copy" | "none" | "cancel") => void } | null,
  library: null as Library | null,
  projectMasters: null as MastersList | null,
  /** What the Frame menu needs of the selected frames (`null` while none is selected or the step is not shown); `refreshSelectionFacts` keeps it. */
  selectionFacts: null as SelectionFacts | null,
});

/** The rows loaded so far, by page. A plain map: Vue only needs to know that it changed. */
const pages = new Map<number, FrameRow[]>();
export const pageVersion = ref(0);
const loadingPages = new Set<number>();
let generation = 0;

export const rowAt = (index: number): FrameRow | undefined => {
  void pageVersion.value;
  return pages.get(Math.floor(index / PAGE_SIZE))?.[index % PAGE_SIZE];
};

export const selectedUrls = (): string[] => ordered(frames.selection, frames.urls);
export const rowCount = (): number => frames.table?.count ?? 0;

function fail(error: unknown): void {
  frames.message = errorText(error);
}

// MARK: Loading

/** Asks Rust for the project's state and the table again; what the window selected stays where it is still shown. */
export async function refresh(): Promise<void> {
  const mine = ++generation;
  try {
    const snapshot = await api.snapshot();
    if (mine !== generation) return;
    frames.snapshot = snapshot;
    if (!snapshot.open) {
      frames.table = null;
      frames.urls = [];
      frames.selection = NO_SELECTION;
      pages.clear();
      pageVersion.value++;
      return;
    }
    const request = frames.request;
    const filter = pruneFilter(request.filter, snapshot.sidebar.sessions.map((session) => session.key));
    if (filter !== request.filter) frames.request = { ...request, filter };
    const [table, urls] = await Promise.all([api.table(frames.request), api.urls(frames.request)]);
    if (mine !== generation) return;
    frames.table = table;
    frames.urls = urls;
    frames.selection = prune(frames.selection, urls);
    pages.clear();
    loadingPages.clear();
    pageVersion.value++;
  } catch (error) {
    fail(error);
  }
}

/** Loads the pages the window needs for the rows `start..end` that it does not hold. */
export async function ensureRows(start: number, end: number): Promise<void> {
  const mine = generation;
  const wanted = missingPages(start, end, PAGE_SIZE, (page) => pages.has(page) || loadingPages.has(page));
  await Promise.all(
    wanted.map(async (page) => {
      loadingPages.add(page);
      try {
        const rows = await api.rows(frames.request, page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
        if (mine === generation) {
          pages.set(page, rows);
          pageVersion.value++;
        }
      } catch (error) {
        fail(error);
      } finally {
        loadingPages.delete(page);
      }
    }),
  );
}

async function ask(): Promise<void> {
  const mine = ++generation;
  frames.loading = true;
  try {
    const [table, urls] = await Promise.all([api.table(frames.request), api.urls(frames.request)]);
    if (mine !== generation) return;
    frames.table = table;
    frames.urls = urls;
    frames.selection = prune(frames.selection, urls);
    pages.clear();
    loadingPages.clear();
    pageVersion.value++;
  } catch (error) {
    fail(error);
  } finally {
    frames.loading = false;
  }
}

// MARK: Sidebar and table

function setRequest(next: TableRequest): void {
  if (sameRequest(frames.request, next)) return;
  frames.request = next;
  void ask();
}

export function chooseSession(key: string, additive: boolean): void {
  frames.page = "frames";
  setRequest({ ...frames.request, filter: pickSession(frames.request.filter, key, additive) });
}
export function chooseGroup(group: GroupId, additive: boolean): void {
  frames.page = "frames";
  setRequest({ ...frames.request, filter: pickGroup(frames.request.filter, group, additive) });
}
export function chooseAll(): void {
  frames.page = "frames";
  setRequest({ ...frames.request, filter: showAll() });
}
export const sortBy = (key: SortKey): void => setRequest({ ...frames.request, sort: toggleSort(frames.request.sort, key) });

/** "Review Selected Frames": the table shows just these frames. */
export function reviewFrames(urls: string[]): void {
  frames.page = "frames";
  setRequest({ ...frames.request, filter: { ...showAll(), only: urls } });
}

export function selectRow(index: number, modifiers: Modifiers): void {
  frames.selection = click(frames.selection, index, frames.urls, modifiers);
}
export const contextRow = (index: number): void => void (frames.selection = contextClick(frames.selection, index, frames.urls));
export const moveSelection = (delta: number, extend: boolean): void => void (frames.selection = move(frames.selection, delta, frames.urls, extend));
export const selectEverything = (): void => void (frames.selection = selectAll(frames.urls));

export function setPlacement(placement: Placement): void {
  frames.previewPlacement = placement;
  try {
    localStorage.setItem("framesPreviewPlacement", placement);
  } catch {
    // The choice is only not kept.
  }
}

// MARK: Edits

async function guarded<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (error) {
    fail(error);
    return undefined;
  }
}

/** Runs a change of the project and shows its result. */
export async function edit(action: import("./types").EditAction): Promise<string | null> {
  const edited = await guarded(() => api.edit(action));
  if (!edited) return null;
  frames.snapshot = edited.snapshot;
  await ask();
  return edited.created;
}

/** Asks before a session is deleted; its frames stay in the project and go back to their night. */
export async function askDeleteSession(id: string, title: string): Promise<void> {
  const hint = (await guarded(() => api.sessions(id)))?.deleteHint ?? "";
  frames.confirm = {
    title: t("Delete “%@”?", title),
    message: hint,
    button: t("Delete Session"),
    run: async () => void (await edit({ kind: "deleteSession", id })),
  };
}

export async function undo(): Promise<void> {
  const snapshot = await guarded(api.undo);
  if (snapshot) {
    frames.snapshot = snapshot;
    await ask();
  }
}
export async function redo(): Promise<void> {
  const snapshot = await guarded(api.redo);
  if (snapshot) {
    frames.snapshot = snapshot;
    await ask();
  }
}

export async function saveProjectFrames(): Promise<boolean> {
  const snapshot = await guarded(api.save);
  if (snapshot) frames.snapshot = snapshot;
  return snapshot !== undefined;
}

export async function removeFrames(urls: string[]): Promise<void> {
  await edit({ kind: "remove", urls });
}

export async function locateMissing(): Promise<void> {
  const folder = await open({ title: t("Locate Missing Frames"), directory: true, multiple: false });
  if (typeof folder !== "string") return;
  const snapshot = await guarded(() => api.locate(folder));
  if (snapshot) {
    frames.snapshot = snapshot;
    await ask();
  }
}

let factsTicket = 0;

/** Asks Rust what the selected frames allow (the answer the context menu is made from), for the items of the Frame menu. The newest ask wins. */
export async function refreshSelectionFacts(): Promise<void> {
  const ticket = ++factsTicket;
  const urls = selectedUrls();
  let facts: SelectionFacts | null = null;
  if (urls.length > 0 && frames.snapshot.open) {
    try {
      facts = selectionFacts(await api.menu(urls, frames.request));
    } catch {
      facts = null;
    }
  }
  if (ticket === factsTicket) frames.selectionFacts = facts;
}

export async function menuFor(urls: string[]): Promise<FrameMenu | undefined> {
  return guarded(() => api.menu(urls, frames.request));
}

// MARK: Adding frames

export async function addPaths(paths: string[]): Promise<void> {
  if (paths.length === 0) return;
  frames.message = null;
  await guarded(() => api.add(paths));
}

/** Asks for frames and adds them; answers whether any were chosen. */
export async function addFramesDialog(): Promise<boolean> {
  const chosen = await open({ title: t("Add Frames…"), multiple: true, directory: false });
  const paths = Array.isArray(chosen) ? chosen : typeof chosen === "string" ? [chosen] : [];
  await addPaths(paths);
  return paths.length > 0;
}

/** Asks for folders and adds the frames in them; answers whether any were chosen. */
export async function addFoldersDialog(): Promise<boolean> {
  const chosen = await open({ title: t("Add Folders…"), multiple: true, directory: true });
  const paths = Array.isArray(chosen) ? chosen : typeof chosen === "string" ? [chosen] : [];
  await addPaths(paths);
  return paths.length > 0;
}

export const cancelImport = (): Promise<void> => api.cancelImport().catch(() => undefined);

let changedTimer: number | undefined;
function onEvent(event: FramesEvent): void {
  if (event.kind === "import") {
    frames.snapshot = { ...frames.snapshot, importing: event.running ? [event.done, event.total] : null };
  } else if (event.kind === "changed") {
    // An import reports after every batch; the table follows a few times a second, not on each.
    if (changedTimer === undefined) {
      changedTimer = window.setTimeout(() => {
        changedTimer = undefined;
        void refresh();
      }, 250);
    }
  } else {
    if (event.message) frames.message = event.message;
    void refresh();
  }
}

let started = false;
/** Follows the events of Rust and the open project. Called once by the step. */
export async function startFrames(): Promise<void> {
  if (started) return;
  started = true;
  try {
    await api.onEvent(onEvent);
    // The settings window moved or deleted the master library.
    await listen("master-library-changed", () => {
      void loadMasters();
      void refresh();
    });
  } catch {
    // Not running inside Tauri.
  }
}

/** Another project is open (or none): what the window knew of the old one goes. */
export function resetFrames(): void {
  frames.request = emptyRequest();
  frames.selection = NO_SELECTION;
  frames.page = "frames";
  frames.library = null;
  frames.projectMasters = null;
  frames.message = null;
  frames.newSession = null;
  frames.renameSession = null;
  frames.calibrationOpen = false;
  frames.calibrationMark = [];
  frames.sessionsOpen = null;
  frames.validity = null;
  frames.confirm = null;
  void api.closeLoupe().catch(() => undefined);
}

let adopted: string | null = null;
/** The step shows the project at `path`: when it is another one than the last, what the window knew of the old one goes. */
export function adoptProject(path: string | null): void {
  if (path === adopted) return;
  adopted = path;
  resetFrames();
}

// MARK: Masters

export async function loadMasters(): Promise<void> {
  const [library, projectMasters] = await Promise.all([guarded(api.library), guarded(api.projectMasters)]);
  if (library) frames.library = library;
  if (projectMasters) frames.projectMasters = projectMasters;
}
