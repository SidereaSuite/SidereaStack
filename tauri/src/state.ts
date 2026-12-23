// What the window shows: the image windows on the surface (SIDEREA-248), each with its view (zoom and pan), its area and the pixel under
// the pointer. The pixels themselves stay in Rust; a window holds only the tile of the visible part (`components/ImageView.vue`).
//
// The tools of the frame (history strip, inspector, status bar, step bar) work on the active window. `state.doc`, `state.view`,
// `state.session` and the like are therefore the fields of the active window, so those components need not know about windows.

import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { reactive } from "vue";
import * as api from "./api";
import { t } from "./i18n";
import { isOpenable } from "./logic/format";
import { actualSize, clampPan, fitView, zoomAt, type Size, type View } from "./logic/viewport";
import { movedCrosshair, viewKeepingVisible, visibleCenterPixel, type Pixel } from "./logic/crosshair";
import { EMPTY_CANVAS, activeLayout, viewFromState, viewStateOf, type CanvasDto, type ViewState } from "./logic/canvas";
import type { Appearance } from "./logic/theme";
import { historyShownFrom, preselected, toggled, type CopyableStep, type SessionSnapshot } from "./logic/history";
import { canSyncViews, syncFollowers } from "./logic/syncViews";
import { defaultValues, type ModuleInfo, type ParameterValue, type ParameterValues } from "./logic/parameters";
import { CROP_MODULE_ID } from "./logic/crop";
import { openChoices, otherImages, referenceTo, withDefaultImages, type ImageChoices, type ImageWindow } from "./logic/imageParameters";
import { DEFAULT_BRUSH, NO_MASK, clampBrush, isPainted, type Brush, type MaskChoice } from "./logic/mask";
import { isProcessing, type WorkflowStepId } from "./logic/workflow";
import { DEFAULT_TEXT_SIZE } from "./logic/scale";
import { DEFAULT_SETTINGS, type Settings } from "./logic/settings";
import { removalOptions, unsavedAmong, type DiscardKind, type RemovalChoice } from "./logic/unsaved";
import { showTextSize } from "./theme";

/** One image window: the image it shows, how it is zoomed and what the session of Rust says about it. */
export interface WindowState {
  id: string;
  doc: api.DocumentDto;
  view: View;
  /** The size of the image area in CSS pixels. */
  box: Size;
  /** Device pixels per CSS pixel of the display the window is on. */
  dpr: number;
  /** The view is the Fit view: a change of the area or of the display fits again. */
  fitted: boolean;
  /** Counts the changes that make the picture on screen another one (apply, undo, a preview picture): the view asks for a new tile. */
  revision: number;
  /** The state of the session in Rust (history, undo, preview); the pictures stay there. */
  session: SessionSnapshot | null;
  readout: api.ReadoutDto | null;
  /** The pixel the keyboard crosshair marks (SIDEREA-269), and its values; `null` while there is none. */
  crosshair: Pixel | null;
  crosshairReadout: api.ReadoutDto | null;
  /** A view that a restored session saved: it is set as soon as the area has a size. */
  pendingView: ViewState | null;
}

const HISTORY_KEY = "historyShown";
/** What was stored for the history strip; storage that cannot be read is the same as nothing stored. */
function storedHistory(): string | null {
  try {
    return localStorage.getItem(HISTORY_KEY);
  } catch {
    return null;
  }
}
const NO_VIEW: View = { scale: 1, x: 0, y: 0 };
const NO_BOX: Size = { w: 0, h: 0 };

export const state = reactive({
  /** Every open image window, by id (also those that are minimized or on another desktop). */
  windows: {} as Record<string, WindowState>,
  /** The arrangement of the windows on the desktops, as Rust answers it. */
  canvas: EMPTY_CANVAS as CanvasDto,
  /** The compare groups and the blink of the windows. */
  groups: [] as api.GroupDto[],
  blink: null as api.BlinkDto | null,
  /** Seconds each image of the blink stays. */
  blinkInterval: 1,
  /** The window the blink is shown in. */
  blinkLead: null as string | null,
  /** The active window's fields, so the frame around the windows reads them like those of a single image. */
  get activeId(): string | null {
    return activeLayout(this.canvas).activeId;
  },
  get doc(): api.DocumentDto | null {
    return activeWindow()?.doc ?? null;
  },
  get view(): View {
    return activeWindow()?.view ?? NO_VIEW;
  },
  set view(view: View) {
    const window = activeWindow();
    if (window) window.view = view;
  },
  get box(): Size {
    return activeWindow()?.box ?? NO_BOX;
  },
  get dpr(): number {
    return activeWindow()?.dpr ?? 1;
  },
  get fitted(): boolean {
    return activeWindow()?.fitted ?? true;
  },
  set fitted(fitted: boolean) {
    const window = activeWindow();
    if (window) window.fitted = fitted;
  },
  get viewRevision(): number {
    return activeWindow()?.revision ?? 0;
  },
  get session(): SessionSnapshot | null {
    return activeWindow()?.session ?? null;
  },
  get readout(): api.ReadoutDto | null {
    return activeWindow()?.readout ?? null;
  },
  get crosshair(): Pixel | null {
    return activeWindow()?.crosshair ?? null;
  },
  get crosshairReadout(): api.ReadoutDto | null {
    return activeWindow()?.crosshairReadout ?? null;
  },
  loading: false,
  error: null as string | null,
  dropping: false,
  appearance: "system" as Appearance,
  extensions: [] as string[],
  /** Every module of the registry whose parameters the inspector can draw. */
  modules: [] as ModuleInfo[],
  /** The module whose inspector is open, and the values its controls hold. */
  selectedId: null as string | null,
  values: {} as ParameterValues,
  /** The window each image parameter of the open module points at, by parameter id (SIDEREA-266). */
  imageChoices: {} as ImageChoices,
  busy: false,
  notice: null as string | null,
  /** The open workflow step: it decides what the tool panel shows. */
  step: "linear" as WorkflowStepId,
  /** The history strip below the image is shown (View → History); kept between runs. */
  historyShown: historyShownFrom(storedHistory()),
  /** Sync Views: every window of the desktop shows the zoom and part of the image of the active one. */
  syncViews: false,
  /** The Text Size setting in percent. */
  textSize: DEFAULT_TEXT_SIZE,
  /** The mask of the open module (`StepMask`), and the brush of the painted mask. */
  mask: { ...NO_MASK } as MaskChoice,
  brush: { ...DEFAULT_BRUSH } as Brush,
  /** The pointer paints on the image instead of panning it. */
  paintMode: false,
  /** The painted mask is laid over the image as a tint. */
  showMask: true,
  /** The histogram of the open image in columns, one list per channel; `null` without an image. */
  histogram: null as number[][] | null,
  /** The steps the Copy Steps dialog lists, `null` while it is closed, and the ticked positions. */
  copyDialog: null as { steps: CopyableStep[]; selected: number[] } | null,
  /** How many steps are on the clipboard for Paste Steps. */
  clipboardLength: 0,
  /** The About window is open (SIDEREA-271). */
  aboutOpen: false,
  /** The live preview runs while a module's inspector is open (Swift: `Workspace.livePreview`); the setting "Live preview by default" starts it. */
  livePreview: DEFAULT_SETTINGS.livePreview,
  /** The header window is open. */
  headerOpen: false,
  /** The file the header window shows when it is not the open image's (a frame of the Frames step, SIDEREA-257). */
  headerPath: null as string | null,
  usage: null as api.UsageDto | null,
  /** The settings (SIDEREA-250); Rust owns them and answers every change. */
  settings: { ...DEFAULT_SETTINGS } as Settings,
  /** The project that is open, and the recent ones of the start dialog. */
  project: null as api.ProjectInfo | null,
  recents: [] as api.RecentProjectDto[],
  /** The home folder, to write `~` in paths. */
  home: null as string | null,
  /** The start dialog was left with a click on Open Image, or an image is open; it comes back when the last window closes. */
  startShown: true,
  /** The snapshot dialog: the window it copies, what Rust suggests, and the choices. `null` while it is closed. */
  snapshotDialog: null as { id: string; plan: api.SnapshotPlan; directory: string; name: string; openAfter: boolean; exists: boolean } | null,
  /** Siderea Viewer can be reached (a Mac with iCloud Drive). */
  viewerAvailable: false,
  /** The question "discard the edits?" that waits for an answer, and the desktop that is being removed (`AppDialogs.vue`). */
  question: null as { kind: DiscardKind; resolve: (discard: boolean) => void } | null,
  desktopRemoval: null as { index: number; choice: RemovalChoice; targets: number[]; count: number; unsaved: number } | null,
  /** Where to get GraXpert, while the "not found" dialog is open. */
  graxpertMissing: null as string | null,
  /** The windows that wait for an answer of GraXpert. */
  waitingForGraxpert: [] as string[],
  /** The image was exported since its last change (a check mark on the Export step). */
  exportedKey: null as string | null,
});

/** The hooks of the image view (`ImageView.vue`) that the bench needs to wait for a drawn tile. */
export const viewControl: { renderNow?: (measure?: boolean) => Promise<TileTiming>; drawnGeneration?: number } = {};

/** What one tile took in the window: the request including the transfer, the drawing on the canvas and the next painted frame. */
export interface TileTiming {
  ipcMs: number;
  drawMs: number;
  paintMs: number;
  outW: number;
  outH: number;
}

/** The window the tools work on. */
export function activeWindow(): WindowState | undefined {
  const id = activeLayout(state.canvas).activeId;
  return id ? state.windows[id] : undefined;
}

const imageSize = (window: WindowState): Size => ({ w: window.doc.width, h: window.doc.height });
const windowOf = (id?: string): WindowState | undefined => (id ? state.windows[id] : activeWindow());

export function setBox(box: Size, id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  window.box = box;
  // A restored session saved this view: it is placed as soon as the area has a size.
  if (window.pendingView && box.w > 0) {
    const saved = window.pendingView;
    window.pendingView = null;
    window.fitted = saved.isFit;
    if (!saved.isFit) {
      window.view = clampPan(viewFromState(saved, box, imageSize(window), window.dpr), box, imageSize(window), window.dpr);
      return;
    }
  }
  if (window.fitted) fit(id);
}

export function setDpr(dpr: number, id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  window.dpr = dpr;
  if (window.fitted) fit(id);
}

export function fit(id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  window.view = fitView(window.box, imageSize(window), window.dpr);
  window.fitted = true;
  viewChanged(window.id);
}

/** 100 %: one image pixel per device pixel, around the centre of the area. */
export function showActualSize(id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  window.view = clampPan(actualSize(window.view, window.box), window.box, imageSize(window), window.dpr);
  window.fitted = false;
  viewChanged(window.id);
}

/** Zooms by `factor` around the CSS position (px, py) of the area. */
export function zoomBy(factor: number, px: number, py: number, id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  window.view = clampPan(zoomAt(window.view, factor, px, py), window.box, imageSize(window), window.dpr);
  window.fitted = false;
  viewChanged(window.id);
}

/** Moves the image to the CSS position (x, y) of its top-left corner, as a drag does. */
export function panTo(x: number, y: number, id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  window.view = clampPan({ ...window.view, x, y }, window.box, imageSize(window), window.dpr);
  window.fitted = false;
  viewChanged(window.id);
}

// ---- the pixel crosshair (SIDEREA-269) -----------------------------------------------------------------------------------

/** The newest request for the values under a crosshair wins: a slow answer for an older position is dropped. */
const crosshairRequests = new Map<string, number>();

/** Asks Rust for the values under the crosshair of a window and keeps them with it. Also called when the picture changed under it. */
export async function refreshCrosshairReadout(id: string): Promise<void> {
  const window = state.windows[id];
  const at = window?.crosshair;
  if (!window || !at) return;
  const ticket = (crosshairRequests.get(id) ?? 0) + 1;
  crosshairRequests.set(id, ticket);
  let readout: api.ReadoutDto | null = null;
  try {
    readout = await api.pixelAt(id, at.x, at.y);
  } catch {
    // The image went away meanwhile; the window is gone or shows nothing to read.
  }
  if (crosshairRequests.get(id) === ticket && state.windows[id]?.crosshair === at) window.crosshairReadout = readout;
}

/** Puts the crosshair on `pixel` and brings the view along when it would leave the area. */
function placeCrosshair(window: WindowState, pixel: Pixel): void {
  window.crosshair = pixel;
  const view = viewKeepingVisible(window.view, window.box, imageSize(window), window.dpr, pixel);
  if (view !== window.view) {
    window.view = view;
    window.fitted = false;
    viewChanged(window.id);
  }
  void refreshCrosshairReadout(window.id);
}

/** Shows the crosshair in the middle of the visible part of the image. */
export function showCrosshair(id?: string): void {
  const window = windowOf(id);
  if (!window || window.box.w === 0) return;
  placeCrosshair(window, visibleCenterPixel(window.view, window.box, imageSize(window), window.dpr));
}

/** Moves the crosshair by whole image pixels, from the middle of the view when there is none yet; it stops at the edge of the image. */
export function moveCrosshair(dx: number, dy: number, id?: string): void {
  const window = windowOf(id);
  if (!window || window.box.w === 0) return;
  const start = visibleCenterPixel(window.view, window.box, imageSize(window), window.dpr);
  placeCrosshair(window, movedCrosshair(window.crosshair, dx, dy, start, imageSize(window)));
}

/** Takes the crosshair away; false when there was none (Escape then goes on to whoever else wants it). */
export function hideCrosshair(id?: string): boolean {
  const window = windowOf(id);
  if (!window?.crosshair) return false;
  window.crosshair = null;
  window.crosshairReadout = null;
  crosshairRequests.delete(window.id);
  return true;
}

/** The menu item and ⌥⌘P: shows the crosshair, or takes it away while it is shown. */
export function toggleCrosshair(id?: string): void {
  const window = windowOf(id);
  if (!window) return;
  if (window.crosshair) hideCrosshair(window.id);
  else showCrosshair(window.id);
}

function newWindow(id: string, doc: api.DocumentDto, pendingView: ViewState | null): WindowState {
  return {
    id, doc, view: { ...NO_VIEW }, box: { ...NO_BOX }, dpr: window.devicePixelRatio || 1, fitted: true, revision: 0, session: null, readout: null,
    crosshair: null, crosshairReadout: null, pendingView,
  };
}

/** Shows an image Rust opened in a window of its own and makes it the active one. */
export async function adoptOpened(opened: api.OpenedDto): Promise<void> {
  state.windows[opened.id] = newWindow(opened.id, opened.document, null);
  state.windows[opened.id]!.session = await api.sessionState(opened.id);
  state.exportedKey = null;
  takeCanvas(opened.canvas);
}

/** Opens a file in a window of its own. */
export async function openFile(path: string): Promise<void> {
  if (state.extensions.length === 0) state.extensions = await api.readableExtensions();
  if (!isOpenable(path, state.extensions)) {
    state.error = t("This file format cannot be opened.");
    return;
  }
  await openWith(path, api.openPath);
}

/** Opens a file in a window of its own with `opener` (Rust reads it), and shows why it did not open. */
async function openWith(path: string, opener: (path: string) => Promise<api.OpenedDto>): Promise<void> {
  state.loading = true;
  state.error = null;
  try {
    await adoptOpened(await opener(path));
  } catch (error) {
    state.error = api.errorText(error);
  } finally {
    state.loading = false;
  }
}

/** The open dialog; opens the files that were chosen, each in a window of its own. */
export async function openDialog(): Promise<void> {
  if (state.extensions.length === 0) state.extensions = await api.readableExtensions();
  const chosen = await open({ multiple: true, directory: false, filters: [{ name: t("Images"), extensions: state.extensions }] });
  const paths = typeof chosen === "string" ? [chosen] : (chosen ?? []);
  for (const path of paths) await openFile(path);
}

/** Open Raw Sensor Data: the dialog offers the camera RAW files, which open as the undeveloped Bayer mosaic (the Debayer module develops it). */
export async function openRawSensorDialog(): Promise<void> {
  const extensions = await api.rawSensorExtensions();
  const chosen = await open({ multiple: true, directory: false, filters: [{ name: t("Camera RAW"), extensions }] });
  const paths = typeof chosen === "string" ? [chosen] : (chosen ?? []);
  for (const path of paths) await openWith(path, api.openRawSensorPath);
}

// MARK: Windows on the surface

/** Takes the arrangement Rust answered: windows that are gone are forgotten, and a window that became the active one resets the tools. */
export function takeCanvas(canvas: CanvasDto): void {
  const before = state.activeId;
  state.canvas = canvas;
  const present = new Set(canvas.desktops.flatMap((layout) => layout.windows.map((window) => window.id)));
  for (const id of Object.keys(state.windows)) if (!present.has(id)) delete state.windows[id];
  state.groups = state.groups.map((group) => ({ ...group, windows: group.windows.filter((id) => present.has(id)) })).filter((group) => group.windows.length >= 2);
  if (state.blinkLead && !present.has(state.blinkLead)) stopBlink();
  if (state.activeId !== before) activeChanged();
}

/** The tools belong to the window that is active now: what was open for the one before is closed (Rust stopped its live preview). */
function activeChanged(): void {
  state.selectedId = null;
  state.mask = { ...NO_MASK };
  state.paintMode = false;
  state.exportedKey = null;
  if (state.blink && state.activeId !== state.blinkLead) stopBlink();
  void refreshHistogram();
  syncOthers();
}

async function arrange(call: () => Promise<CanvasDto>): Promise<void> {
  try {
    takeCanvas(await call());
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** The surface got another size. */
export const setSurfaceSize = (width: number, height: number): Promise<void> => arrange(() => api.setCanvasSize(width, height));

export function activateWindow(id: string): Promise<void> | void {
  if (state.activeId !== id) return arrange(() => api.activateWindow(id));
}
/** Closes a window; asks first when its image has edits that no export, edit project or session holds. */
export async function closeWindow(id: string): Promise<void> {
  if (!(await askDiscard("closeWindow", [id]))) return;
  await arrange(() => api.closeWindow(id));
}

/** Asks whether to discard the unsaved edits of `ids` (every window without `ids`) when there are some: true when there are none or the
 * person chose to discard them. The rule, which window has unsaved edits, is Rust's. */
export async function askDiscard(kind: DiscardKind, ids: readonly string[] | null = null): Promise<boolean> {
  let unsaved: string[];
  try {
    unsaved = unsavedAmong(await api.unsavedWindows(), ids);
  } catch {
    return true;
  }
  if (unsaved.length === 0) return true;
  if (state.question) state.question.resolve(false);
  return new Promise<boolean>((resolve) => {
    state.question = { kind, resolve };
  });
}

/** The answer to the question that is open. */
export function answerQuestion(discard: boolean): void {
  const question = state.question;
  state.question = null;
  question?.resolve(discard);
}

/** Removes a desktop at once when it is empty; otherwise asks where its images go (move them, or discard them). */
export async function requestRemoveDesktop(index: number): Promise<void> {
  const layout = state.canvas.desktops[index];
  const count = layout?.windows.length ?? 0;
  if (count === 0) {
    await removeDesktop(index, null);
    return;
  }
  const options = removalOptions(state.canvas.desktops.length, index, state.canvas.removalTargets[index] ?? null);
  const unsaved = unsavedAmong(await api.unsavedWindows().catch(() => []), layout?.windows.map((window) => window.id) ?? []).length;
  state.desktopRemoval = { index, choice: options.choice, targets: options.targets, count, unsaved };
}

export async function confirmRemoveDesktop(): Promise<void> {
  const removal = state.desktopRemoval;
  state.desktopRemoval = null;
  if (removal) await removeDesktop(removal.index, removal.choice);
}

/** Quit (the Quit item, Cmd+Q, the close button of the window): asks when edits would be lost, then ends the app. */
export async function requestQuit(beforeQuit?: () => Promise<void>): Promise<void> {
  if (!(await askDiscard("quit"))) return;
  try {
    await beforeQuit?.();
  } catch {
    // A project whose windows could not be saved does not keep the app from ending: the question was answered.
  }
  await api.quitApp();
}

export const closeActiveWindow = (): Promise<void> | void => (state.activeId ? closeWindow(state.activeId) : undefined);
export const toggleMaximize = (id: string): Promise<void> => arrange(() => api.toggleMaximize(id));
export const toggleRollUp = (id: string): Promise<void> => arrange(() => api.toggleRollUp(id));
export const minimizeWindow = (id: string): Promise<void> => arrange(() => api.minimizeWindow(id));
export const restoreWindow = (id: string): Promise<void> => arrange(() => api.restoreWindow(id));
export const tileWindows = (): Promise<void> => arrange(() => api.tileWindows());
export const cascadeWindows = (): Promise<void> => arrange(() => api.cascadeWindows());
export const activateNeighbour = (forward: boolean): Promise<void> => arrange(() => api.activateNeighbour(forward));
export const nudgeWindow = (id: string, dx: number, dy: number, resize: boolean): Promise<void> => arrange(() => api.nudgeWindow(id, dx, dy, resize));
export const addDesktop = (): Promise<void> => arrange(() => api.addDesktop());
export const selectDesktop = (index: number): Promise<void> => arrange(() => api.selectDesktop(index));
export const renameDesktop = (index: number, name: string): Promise<void> => arrange(() => api.renameDesktop(index, name));
export const removeDesktop = (index: number, to: number | null): Promise<void> => arrange(() => api.removeDesktop(index, to));
export const moveWindowToDesktop = (id: string, index: number): Promise<void> => arrange(() => api.moveWindowToDesktop(id, index));
export const moveWindowToNewDesktop = (id: string): Promise<void> => arrange(() => api.moveWindowToNewDesktop(id));

// A drag sends a frame per pointer move: one request at a time, the newest frame wins, so the window never queues up old positions.
let framePending: (() => Promise<CanvasDto>) | null = null;
let frameBusy = false;
async function pumpFrames(): Promise<void> {
  frameBusy = true;
  try {
    while (framePending) {
      const call = framePending;
      framePending = null;
      takeCanvas(await call());
    }
  } catch (error) {
    state.notice = api.errorText(error);
  } finally {
    frameBusy = false;
  }
}
function sendFrame(call: () => Promise<CanvasDto>): void {
  framePending = call;
  if (!frameBusy) void pumpFrames();
}
export const dragWindowTo = (id: string, x: number, y: number): void => sendFrame(() => api.moveWindow(id, x, y));
export const setWindowFrame = (id: string, frame: { x: number; y: number; width: number; height: number }): void =>
  sendFrame(() => api.setWindowFrame(id, frame.x, frame.y, frame.width, frame.height));

// MARK: Session files

/** The views of every window as the session file keeps them. */
export function savedViews(): api.SavedView[] {
  return Object.values(state.windows)
    .filter((window) => window.box.w > 0)
    .map((window) => ({ id: window.id, ...viewStateOf(window.view, window.box, { w: window.doc.width, h: window.doc.height }, window.dpr, window.fitted) }));
}

/** Asks for a folder name and saves every window as a session. */
export async function saveSessionAs(): Promise<void> {
  if (Object.keys(state.windows).length === 0) return;
  const chosen = await save({ defaultPath: "Session.sidereasession", filters: [{ name: t("Siderea session"), extensions: ["sidereasession"] }] });
  if (typeof chosen !== "string") return;
  await guarded(async () => {
    await api.saveSession(chosen, savedViews());
    state.notice = t("Saved %@", chosen.split("/").pop() ?? chosen);
  });
}

/** Opens a session package: the windows that are open now are replaced. */
export async function openSession(path: string): Promise<void> {
  // The windows that are open are replaced.
  if (!(await askDiscard("replaceWindows"))) return;
  state.loading = true;
  state.error = null;
  try {
    state.notice = await takeRestored(await api.openSession(path));
  } catch (error) {
    state.error = api.errorText(error);
  } finally {
    state.loading = false;
  }
}

/** Replaces the windows with those a session or a project's workspace brought back; the answer is the notice about it. */
export async function takeRestored(restored: api.RestoredDto): Promise<string> {
  state.windows = {};
  for (const entry of restored.windows) {
    state.windows[entry.id] = newWindow(entry.id, entry.document, entry.view);
    state.windows[entry.id]!.session = await api.sessionState(entry.id);
  }
  state.groups = [];
  stopBlink();
  state.canvas = EMPTY_CANVAS;
  takeCanvas(restored.canvas);
  return restored.failures.length > 0
    ? t("Could not open %lld windows: %@", restored.failures.length, restored.failures[0] ?? "")
    : t("Opened %lld windows", restored.windows.length);
}

export async function openSessionDialog(): Promise<void> {
  const chosen = await open({ multiple: false, directory: true });
  if (typeof chosen === "string") await openSession(chosen);
}

/** Opens an edit project in a window of its own: the original with its history, masks and companion images. */
export async function openEditProject(path: string): Promise<void> {
  state.loading = true;
  state.error = null;
  try {
    const { opened, failure } = await api.editProjectOpen(path);
    await adoptOpened(opened);
    if (failure) state.notice = failure;
  } catch (error) {
    state.error = api.errorText(error);
  } finally {
    state.loading = false;
  }
}

/** Files and packages dropped onto the window: images open in windows of their own, a session replaces the windows. */
export async function openDropped(paths: string[]): Promise<void> {
  const items = await api.classifyDrop(paths);
  const session = items.find((item) => item.kind === "session");
  if (session) {
    await openSession(session.path);
    return;
  }
  for (const item of items) {
    if (item.kind === "image") await openFile(item.path);
    else if (item.kind === "editProject") await openEditProject(item.path);
  }
}

// MARK: Comparing windows

/** The view of a window as a compare group shares it. */
function linkedViewOf(window: WindowState): api.LinkedView {
  return viewStateOf(window.view, window.box, { w: window.doc.width, h: window.doc.height }, window.dpr, window.fitted);
}

/** The views the other windows take: Fit stays Fit, any other view shows the same point at the same zoom. */
function follow(followers: api.Follow[]): void {
  for (const entry of followers) {
    const window = state.windows[entry.id];
    if (!window) continue;
    window.fitted = entry.isFit;
    if (entry.isFit) window.view = fitView(window.box, imageSize(window), window.dpr);
    else window.view = clampPan(viewFromState(entry, window.box, imageSize(window), window.dpr), window.box, imageSize(window), window.dpr);
  }
}

/** The views the windows of a group show now, for the rule that tells which ones still have to change. */
function currentViews(ids: string[]): [string, api.LinkedView][] {
  return ids.flatMap((id) => (state.windows[id] ? [[id, linkedViewOf(state.windows[id])] as [string, api.LinkedView]] : []));
}

const groupOf = (id: string): api.GroupDto | undefined => state.groups.find((group) => group.windows.includes(id));

/** A window of a compare group changed its view: when it is the one the user works in, the others take it (Rust decides who and what). */
let syncing = false;
let syncAgain: string | null = null;
function viewChanged(id: string): void {
  if (state.activeId === id) syncOthers();
  const group = groupOf(id);
  if (!group || !group.isLinked || state.activeId !== id) return;
  if (syncing) {
    syncAgain = id;
    return;
  }
  syncing = true;
  const window = state.windows[id];
  if (!window) return;
  void api
    .compareSet(id, linkedViewOf(window), currentViews(group.windows.filter((other) => other !== id)))
    .then(follow)
    .catch((error) => (state.notice = api.errorText(error)))
    .finally(() => {
      syncing = false;
      const again = syncAgain;
      syncAgain = null;
      if (again) viewChanged(again);
    });
}

// MARK: Sync Views and the history strip

/** The windows of the shown desktop take the view of the active one while Sync Views is on (Swift: `Workspace.syncOthersToActive`). Windows with no area yet wait. */
function syncOthers(): void {
  const id = state.activeId;
  const lead = id ? state.windows[id] : undefined;
  if (!state.syncViews || !id || !lead || lead.box.w === 0) return;
  const shown = activeLayout(state.canvas).windows.map((window) => window.id).filter((other) => state.windows[other]?.box.w);
  follow(syncFollowers(shown, id, linkedViewOf(lead)));
}

/** Sync Views on or off; switching it on makes the other windows follow the active one at once. Needs a second window to be switched on. */
export function toggleSyncViews(): void {
  if (!state.syncViews && !canSyncViews(activeLayout(state.canvas).windows.length)) {
    state.notice = t("Sync Views needs two image windows.");
    return;
  }
  state.syncViews = !state.syncViews;
  syncOthers();
}

/** Shows or hides the history strip. */
export function toggleHistory(): void {
  state.historyShown = !state.historyShown;
  try {
    localStorage.setItem(HISTORY_KEY, String(state.historyShown));
  } catch {
    // The choice then holds until the app closes.
  }
}

/** Makes these windows a compare group (the first is the lead): what "Open with Its Variants" does with the results of one run. */
export async function compareWindows(ids: string[]): Promise<void> {
  const lead = state.windows[ids[0] ?? ""];
  if (!lead || ids.length < 2) return;
  try {
    follow(await api.compareForm(ids, linkedViewOf(lead)));
    state.groups = await api.compareGroups();
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** Compares the windows of the shown desktop: the active one first, the others in the order they stand. A second call ends the comparison. */
export async function toggleComparison(): Promise<void> {
  const id = state.activeId;
  if (!id) return;
  try {
    if (groupOf(id)) {
      await api.compareLeave(id);
      stopBlink();
    } else {
      const ids = [id, ...activeLayout(state.canvas).windows.filter((window) => !window.isMinimized && window.id !== id).map((window) => window.id)];
      if (ids.length < 2) {
        state.notice = t("Open a second image to compare.");
        return;
      }
      const lead = state.windows[id];
      if (!lead) return;
      follow(await api.compareForm(ids, linkedViewOf(lead)));
    }
    state.groups = await api.compareGroups();
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** Link or unlink the windows of the group of the active window; linking makes the others take its view. */
export async function toggleLink(windowId?: string): Promise<void> {
  const id = windowId ?? state.activeId;
  const group = id ? groupOf(id) : undefined;
  const lead = id ? state.windows[id] : undefined;
  if (!id || !group || !lead) return;
  try {
    if (group.isLinked) await api.compareUnlink(id);
    else follow(await api.compareLink(id, linkedViewOf(lead), currentViews(group.windows.filter((other) => other !== id))));
    state.groups = await api.compareGroups();
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

let blinkTimer: number | undefined;

function runBlinkTimer(): void {
  window.clearTimeout(blinkTimer);
  if (!state.blink?.isRunning) return;
  blinkTimer = window.setTimeout(async () => {
    try {
      state.blink = await api.blinkTick();
    } catch {
      state.blink = null;
    }
    runBlinkTimer();
  }, (state.blink.interval ?? 1) * 1000);
}

export function stopBlink(): void {
  window.clearTimeout(blinkTimer);
  state.blink = null;
  state.blinkLead = null;
  void api.blinkStop();
}

/** Starts the blink in the active window through the images of its group, or stops it. */
export async function toggleBlink(windowId?: string): Promise<void> {
  const id = windowId ?? state.activeId;
  if (!id) return;
  if (state.blink) {
    stopBlink();
    return;
  }
  try {
    state.blink = await api.blinkStart(id, state.blinkInterval);
    state.blinkLead = state.blink ? id : null;
    runBlinkTimer();
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** Space: stops the blink on the image shown, or runs it again. */
export async function toggleBlinkRunning(): Promise<void> {
  if (!state.blink) return;
  state.blink = await api.blinkToggle();
  runBlinkTimer();
}

export async function setBlinkInterval(seconds: number): Promise<void> {
  state.blinkInterval = seconds;
  if (!state.blink) return;
  state.blink = await api.blinkSetInterval(seconds);
  runBlinkTimer();
}

/** The arrow keys while the blink runs: the previous or the next image, which then stays. */
export async function stepBlink(forward: boolean): Promise<void> {
  if (!state.blink) return;
  state.blink = await api.blinkStep(forward);
}

// MARK: Session

/** The view of a window shows another picture when its image or its live preview picture changed; the histogram follows the active image. */
function takeSnapshot(id: string, snapshot: SessionSnapshot): void {
  const window = state.windows[id];
  if (!window) return;
  const previous = window.session;
  // A late event of an older state is ignored.
  if (previous && snapshot.revision < previous.revision) return;
  window.session = snapshot;
  const preview = snapshot.preview;
  if (!previous || previous.revision === snapshot.revision) return;
  const pictureChanged =
    previous.active !== snapshot.active ||
    previous.history.length !== snapshot.history.length ||
    previous.preview.revision !== preview.revision ||
    previous.preview.hasPicture !== preview.hasPicture ||
    previous.showsBefore !== snapshot.showsBefore ||
    // The mask overlay is part of the tile.
    (state.showMask && previous.paint.revision !== snapshot.paint.revision);
  if (pictureChanged) window.revision += 1;
  const imageChanged = previous.active !== snapshot.active || previous.history.length !== snapshot.history.length;
  // A window whose image changed leaves its compare group: it no longer shows what the others show.
  if (imageChanged && groupOf(id)) void leaveComparison(id);
  if (imageChanged && id === state.activeId) void refreshHistogram();
}

async function leaveComparison(id: string): Promise<void> {
  try {
    await api.compareLeave(id);
    state.groups = await api.compareGroups();
    if (state.blink && !state.groups.some((group) => group.windows.includes(state.blinkLead ?? ""))) stopBlink();
  } catch {
    // The group is gone with the window.
  }
}

export async function refreshHistogram(): Promise<void> {
  try {
    state.histogram = (await api.histogram(HISTOGRAM_COLUMNS, state.settings.histogramLogScale))?.channels ?? null;
  } catch {
    state.histogram = null;
  }
}
const HISTOGRAM_COLUMNS = 256;

/** Reads again what Rust wrote in the language of the moment: the names of the modules and parameters and the labels of the desktops. Called
 * when the language changes; the texts the window writes itself follow on their own (`t()` reads the language). */
export async function refreshTranslated(): Promise<void> {
  try {
    state.modules = await api.modules();
    state.canvas = await api.canvasState();
  } catch {
    // Not running inside Tauri: the window has no Rust texts to read again.
  }
}

/** Loads the modules and follows the session of Rust. Called once at start. */
export async function startSession(): Promise<void> {
  state.modules = await api.modules();
  state.canvas = await api.canvasState();
  await listen<{ id: string; snapshot: SessionSnapshot }>("session-changed", (event) => takeSnapshot(event.payload.id, event.payload.snapshot));
}

export const selectedModule = (): ModuleInfo | undefined => state.modules.find((module) => module.id === state.selectedId);

/** Opens the inspector of a module with its default values; a second click closes it. */
export function selectModule(id: string): void {
  if (state.selectedId === id) {
    closeInspector();
    return;
  }
  state.selectedId = id;
  startValues();
  state.mask = { ...NO_MASK };
  state.paintMode = false;
  void api.cancelPreview();
  void api.setShowsBefore(false);
  // The plot of the inspector is read again with the module: what was read when the window opened may be missing or from another image.
  void refreshHistogram();
}

export function closeInspector(): void {
  state.selectedId = null;
  state.mask = { ...NO_MASK };
  state.paintMode = false;
  void api.cancelPreview();
  void api.setShowsBefore(false);
}

/** Restarts the live preview with the values and the mask as they are now. */
function previewAgain(): void {
  // The crop rectangle is edited on the whole image: the preview of the cut would take the picture away from under it (SIDEREA-272).
  if (!state.selectedId || state.selectedId === CROP_MODULE_ID) return;
  // Live preview off (the switch of the inspector, the setting "Live preview by default"): nothing runs until the step is applied.
  if (!state.livePreview) return;
  api.startPreview(state.selectedId, state.values, state.mask, currentChoices()).catch((error) => (state.error = api.errorText(error)));
}

// MARK: Image parameters (SIDEREA-266)

/** The open image windows in the order they were opened, as an image parameter sees them. */
const imageWindows = (): ImageWindow[] =>
  Object.values(state.windows).map((window) => ({ id: window.id, title: window.doc.name, path: window.doc.path }));

/** The other open images an image parameter of the active window can point at. */
export const otherImageWindows = (): ImageWindow[] => otherImages(imageWindows(), state.activeId);

/** The default values of the open module: an image parameter starts on the first other open image, so a module that combines two images
 * works at once. */
function startValues(): void {
  const module = selectedModule();
  const started = module ? withDefaultImages(module, defaultValues(module.parameters), otherImageWindows()) : { values: {}, choices: {} };
  state.values = started.values;
  state.imageChoices = started.choices;
}

/** What Rust gets next to the values: the windows of the image parameters that are still open. */
const currentChoices = (): ImageChoices => openChoices(state.imageChoices, otherImageWindows());

/** The menu of an image parameter chose a window (or none, with an empty id). */
export function setImage(parameterId: string, windowId: string): void {
  const chosen = otherImageWindows().find((window) => window.id === windowId);
  const choices = { ...state.imageChoices };
  if (chosen) choices[parameterId] = chosen.id;
  else delete choices[parameterId];
  state.imageChoices = choices;
  setValue(parameterId, { image: chosen ? referenceTo(chosen) : null });
}

/** A control changed: the live preview runs with the new values. */
export function setValue(id: string, value: ParameterValue): void {
  state.values = { ...state.values, [id]: value };
  previewAgain();
}

/** Several controls changed at once (the Stretch panel's channel choice, Autozero, a marker dragged): the live preview runs once. */
export function setValues(values: ParameterValues): void {
  state.values = values;
  previewAgain();
}

export function resetValues(): void {
  if (!selectedModule()) return;
  startValues();
  state.mask = { ...NO_MASK };
  void api.cancelPreview();
}

/** The mask of the step changed (kind, growth or softness): the preview runs through it. */
export function setMask(mask: MaskChoice): void {
  state.mask = mask;
  if (!isPainted(mask.kind)) state.paintMode = false;
  previewAgain();
}

/** The before/after toggle of the live preview. */
export function setShowsBefore(showsBefore: boolean): void {
  void api.setShowsBefore(showsBefore);
}

/** Turns the live preview on or off for the whole session (Swift: `Workspace.livePreview`); off stops the preview that runs, on starts it again. */
export function setLivePreview(on: boolean): void {
  state.livePreview = on;
  if (on) {
    previewAgain();
    return;
  }
  void api.cancelPreview();
  void api.setShowsBefore(false);
}

// MARK: Display of the image windows (SIDEREA-268)

/** Switches the automatic stretch of a window (the "Auto" pill, ⇧⌘A); the windows of a linked compare group follow. */
export async function setAutoStretch(id: string, on: boolean): Promise<void> {
  try {
    for (const switched of await api.setAutoStretch(id, on)) showDisplay(switched, { autoStretch: on });
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** Switches a window between one shared stretch curve for all channels and one per channel. */
export async function setLinkedChannels(id: string, on: boolean): Promise<void> {
  try {
    await api.setLinkedChannels(id, on);
    showDisplay(id, { linkedChannels: on });
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

/** The window shows its image with another display state: it asks Rust for a new picture. */
function showDisplay(id: string, display: Partial<Pick<api.DocumentDto, "autoStretch" | "linkedChannels">>): void {
  const window = state.windows[id];
  if (!window) return;
  Object.assign(window.doc, display);
  window.revision += 1;
}

/** The menu item and ⇧⌘A: switches the stretch of the window `id` (the active one without an id) the other way. */
export async function toggleAutoStretch(id?: string): Promise<void> {
  const window = windowOf(id);
  if (window) await setAutoStretch(window.id, !window.doc.autoStretch);
}

/** The menu item and the toolbar switch: links or unlinks the channels of the window `id` (the active one without an id). */
export async function toggleLinkedChannels(id?: string): Promise<void> {
  const window = windowOf(id);
  if (window) await setLinkedChannels(window.id, !window.doc.linkedChannels);
}

async function guarded(work: () => Promise<void>): Promise<void> {
  state.busy = true;
  state.notice = null;
  try {
    await work();
  } catch (error) {
    state.notice = api.errorText(error);
  } finally {
    state.busy = false;
  }
}

/** Writes the step into the history; the controls go back to their defaults, which suit the new image. */
export async function applySelected(): Promise<void> {
  const module = selectedModule();
  if (!module || state.busy) return;
  await guarded(async () => {
    const companion = await api.applyModule(module.id, state.values, state.mask, currentChoices());
    // The second image the step made (the stars of Remove Stars) opens as a window of its own; the image of the step stays the active one.
    if (companion) await adoptOpened(companion);
    startValues();
    state.mask = { ...NO_MASK };
    void api.setShowsBefore(false);
  });
}

// MARK: Mask painting

export function setBrush(brush: Brush): void {
  state.brush = clampBrush(brush);
}

/** Paint on the image: the pointer draws the mask instead of moving the image. */
export function setPaintMode(on: boolean): void {
  state.paintMode = on;
}

/** The pointer in image pixels while the brush is down. */
export const strokeStart = (x: number, y: number): Promise<void> => api.beginStroke(state.brush, x, y);
export const strokeMove = (x: number, y: number): Promise<void> => api.extendStroke(x, y);
export const strokeEnd = (): Promise<void> => api.endStroke();
export const fillMask = (): Promise<void> => api.fillMask();
export const clearMask = (): Promise<void> => api.clearMask();
export const undoPaint = (): Promise<boolean> => api.undoPaint();
export const redoPaint = (): Promise<boolean> => api.redoPaint();

// MARK: Copy and paste steps

/** Opens the Copy Steps dialog for the open image. From a history entry (`upTo`) the steps up to it are ticked, from the menu all. */
export async function openCopySteps(upTo?: number): Promise<void> {
  if (!state.doc) return;
  const steps = await api.copyableSteps();
  if (steps.length === 0) return;
  state.copyDialog = { steps, selected: preselected(steps, upTo) };
}

export function toggleCopyStep(position: number): void {
  const dialog = state.copyDialog;
  if (dialog) dialog.selected = toggled(dialog.steps, dialog.selected, position);
}

/** Puts the ticked steps on the clipboard and closes the dialog. */
export async function confirmCopySteps(): Promise<void> {
  const dialog = state.copyDialog;
  if (!dialog) return;
  state.copyDialog = null;
  if (dialog.selected.length === 0) return;
  state.clipboardLength = await api.copySteps(dialog.selected);
  state.notice = t("Copied %lld steps", state.clipboardLength);
}

/** Applies the copied steps to the open image: each is a history step of its own with the same values; one that fails takes the rest back. */
export async function pasteSteps(): Promise<void> {
  if (!state.doc || state.clipboardLength === 0 || state.busy) return;
  await guarded(async () => {
    const pasted = await api.pasteSteps();
    state.notice = t("Pasted %lld steps", pasted.count);
    // As after applying the steps by hand: the second images they made (the stars of Remove Stars) open as windows of their own.
    for (const opened of pasted.opened) await adoptOpened(opened);
  });
}

export const undo = (): Promise<void> => guarded(() => api.undo());
export const redo = (): Promise<void> => guarded(() => api.redo());
/** Opens a step. Another step closes the open module (docs: "Opening another step closes the open module"); the same step keeps it. */
export const showStep = (step: WorkflowStepId): void => {
  if (step !== state.step || !isProcessing(step)) closeInspector();
  state.step = step;
};
export const jumpTo = (position: number): Promise<void> => guarded(() => api.jumpTo(position));

/** Asks for a file name and writes the current state of the image. */
export async function exportAs(kind: api.ExportKind): Promise<void> {
  if (!state.doc) return;
  const extension = kind === "tiff16" ? "tif" : "png";
  const base = state.doc.name.replace(/\.[^.]+$/, "");
  const chosen = await save({ defaultPath: `${base}.${extension}`, filters: [{ name: kind === "tiff16" ? "TIFF" : "PNG", extensions: [extension] }] });
  if (typeof chosen !== "string") return;
  await guarded(() => api.exportImage(chosen, kind));
  if (!state.notice) {
    state.notice = t("Exported %@", chosen.split("/").pop() ?? chosen);
    state.exportedKey = historyKey();
  }
}

/** Identifies the state of the image's history, for what is only true until the image changes (it was exported). */
export const historyKey = (): string | null => (state.session ? `${state.session.active}/${state.session.history.length}` : null);

/** Reads the CPU load and the memory of the app for the status bar. */
export async function refreshUsage(): Promise<void> {
  try {
    state.usage = await api.usage();
  } catch {
    state.usage = null;
  }
}

/** Opens the header window of the open file. */
export function showHeader(): void {
  if (!state.doc) return;
  state.headerPath = null;
  state.headerOpen = true;
}

/** Opens the header window of a frame's file. */
export function showHeaderOf(path: string): void {
  state.headerPath = path;
  state.headerOpen = true;
}

/** The Text Size setting: scales the fonts and the text-bound lengths and is kept for the next start. */
export function setTextSize(percent: number): void {
  state.textSize = percent;
  showTextSize(percent);
  // The least window size grows with the text size, but never beyond the screen (Swift: `UIScale.minimumWindowSize`).
  api.setMinimumSize(percent / 100).catch(() => undefined);
}
