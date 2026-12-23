// The bridge to Rust: one function per command of `src-tauri/src/lib.rs`. A command that fails rejects with a text.

import { invoke } from "@tauri-apps/api/core";
import type { ModuleInfo, ParameterValues } from "./logic/parameters";
import type { CopyableStep, SessionSnapshot } from "./logic/history";
import type { ImportedSpectralCurve } from "./logic/parameters";
import type { Brush } from "./logic/mask";
import { brushPayload, stepMaskPayload, type MaskChoice } from "./logic/mask";
import type { CanvasDto, ViewState } from "./logic/canvas";
import type { Menu } from "./logic/menuModel";
import type { Settings } from "./logic/settings";
import type { HelpTopic, HelpWindowState } from "./logic/help";

/** What the window learns about an opened image, and how long each step took in Rust. */
export interface DocumentDto {
  generation: number;
  name: string;
  path: string;
  width: number;
  height: number;
  channels: number;
  readMs: number;
  stretchMs: number;
  pyramidMs: number;
  /** How the window displays the image: the "Auto" pill and the Linked Channels switch (SIDEREA-268). */
  autoStretch: boolean;
  linkedChannels: boolean;
  /** What the header says about the capture, for the Image section: label and ready-to-show value. */
  fields: { label: string; value: string }[];
}

/** The visible part of the image in device pixels (`renderRequest` of `logic/viewport.ts`, plus the image it is meant for). */
export interface RenderRequest {
  generation: number;
  x0: number;
  y0: number;
  scale: number;
  outW: number;
  outH: number;
  /** Lay the painted mask over the tile in this tint (`outside`: the step works outside the painted part). */
  overlay?: { red: number; green: number; blue: number; opacity: number; outside: boolean };
}

export interface ReadoutDto {
  x: number;
  y: number;
  channels: { label: string; value: string }[];
}

/** The text of a rejected command (or of any other error). */
export function errorText(error: unknown): string {
  return typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
}

/** An image that opened in a window of its own. */
export interface OpenedDto {
  id: string;
  document: DocumentDto;
  canvas: CanvasDto;
}
export const openPath = (path: string): Promise<OpenedDto> => invoke("open_path", { path });
export const pixelAt = (id: string, x: number, y: number): Promise<ReadoutDto | null> => invoke("pixel_at", { id, x, y });
export const readableExtensions = (): Promise<string[]> => invoke("readable_extensions");
/** A camera RAW file as the undeveloped Bayer mosaic, in a window of its own (Open Raw Sensor Data). */
export const openRawSensorPath = (path: string): Promise<OpenedDto> => invoke("open_raw_sensor_path", { path });
/** The extensions of the camera RAW files the Open Raw Sensor Data dialog offers. */
export const rawSensorExtensions = (): Promise<string[]> => invoke("raw_sensor_extensions");

/** The visible part of the image: `outW * outH * 4` bytes of RGBA, as the raw body of the response. */
export async function renderView(id: string, request: RenderRequest): Promise<Uint8ClampedArray<ArrayBuffer>> {
  const bytes = await invoke<ArrayBuffer>("render_view", { id, request });
  return new Uint8ClampedArray(bytes);
}

/** The same part without the live preview: the left half of the split view. */
export async function renderViewBefore(id: string, request: RenderRequest): Promise<Uint8ClampedArray<ArrayBuffer>> {
  const bytes = await invoke<ArrayBuffer>("render_view_before", { id, request });
  return new Uint8ClampedArray(bytes);
}

// The session (SIDEREA-239): the modules, the live preview, apply, undo and redo, the export. The history lives in Rust.
export const modules = (): Promise<ModuleInfo[]> => invoke("modules");
/** The session of a window; without an id the active one. `null` when there is no such image. */
export const sessionState = (id?: string): Promise<SessionSnapshot | null> => invoke("session_state", { id: id ?? null });
/** `images` names the window each image parameter points at, by parameter id (SIDEREA-266). */
export const startPreview = (moduleId: string, parameters: ParameterValues, mask?: MaskChoice, images?: Record<string, string>): Promise<void> =>
  invoke("start_preview", { moduleId, parameters, mask: mask ? stepMaskPayload(mask) : null, images: images ?? null });
export const cancelPreview = (): Promise<void> => invoke("cancel_preview");
/** Answers the window of the second image the step made (the stars of Remove Stars), `null` for a step without one. */
export const applyModule = (moduleId: string, parameters: ParameterValues, mask?: MaskChoice, images?: Record<string, string>): Promise<OpenedDto | null> =>
  invoke("apply_module", { moduleId, parameters, mask: mask ? stepMaskPayload(mask) : null, images: images ?? null });
export const undo = (): Promise<void> => invoke("undo");
export const redo = (): Promise<void> => invoke("redo");
export const jumpTo = (position: number): Promise<void> => invoke("jump_to", { position });
export const setShowsBefore = (showsBefore: boolean): Promise<void> => invoke("set_shows_before", { showsBefore });
/** Switches the automatic stretch of a window; answers the windows that were switched (a linked compare group follows). */
export const setAutoStretch = (id: string, autoStretch: boolean): Promise<string[]> => invoke("set_auto_stretch", { id, autoStretch });
export const setLinkedChannels = (id: string, linkedChannels: boolean): Promise<void> => invoke("set_linked_channels", { id, linkedChannels });

/** The histogram of the open image in columns, one list per channel. */
export const histogram = (columns: number, log: boolean): Promise<{ channels: number[][] } | null> => invoke("histogram", { columns, log });
export const autoCurvePivot = (): Promise<number | null> => invoke("auto_curve_pivot");

// The painted mask (SIDEREA-167): points are image pixels.
export const beginStroke = (brush: Brush, x: number, y: number): Promise<void> => invoke("begin_stroke", { brush: brushPayload(brush), x, y });
export const extendStroke = (x: number, y: number): Promise<void> => invoke("extend_stroke", { x, y });
export const endStroke = (): Promise<void> => invoke("end_stroke");
export const fillMask = (): Promise<void> => invoke("fill_mask");
export const clearMask = (): Promise<void> => invoke("clear_mask");
export const undoPaint = (): Promise<boolean> => invoke("undo_paint");
export const redoPaint = (): Promise<boolean> => invoke("redo_paint");

// Copy Steps and Paste Steps (SIDEREA-223).
export const copyableSteps = (): Promise<CopyableStep[]> => invoke("copyable_steps");
export const copySteps = (positions: number[]): Promise<number> => invoke("copy_steps", { positions });
export const clipboardLength = (): Promise<number> => invoke("clipboard_len");
/** How many steps Paste Steps applied, and the windows of the second images they made. */
export const pasteSteps = (): Promise<{ count: number; opened: OpenedDto[] }> => invoke("paste_steps");

/** The cards of the header of the open file, in file order. */
export interface FileHeaderDto {
  name: string;
  format: string;
  cards: { keyword: string; value: string; comment: string }[];
}
export const fileHeader = (): Promise<FileHeaderDto> => invoke("file_header");

/** Reads a spectral curve from a CSV file as the value of a spectral curve parameter. */
export const importSpectralCurve = (path: string): Promise<{ spectralCurve: ImportedSpectralCurve }> => invoke("import_spectral_curve", { path });

/** CPU load (percent of one core) and memory of the app. */
export interface UsageDto {
  cpuPercent: number | null;
  memoryBytes: number | null;
  cores: number;
}
export const usage = (): Promise<UsageDto> => invoke("usage");

export type ExportKind = "tiff16" | "png16";
export const exportImage = (path: string, kind: ExportKind): Promise<void> => invoke("export_image", { path, kind });

// Development builds only (`devBench.ts`, PERFORMANCE.md): in a release build these answer nothing.
export const benchSleep = (ms: number): Promise<void> => invoke("bench_sleep", { ms });
export const benchFile = (): Promise<string | null> => invoke("bench_file");
export const benchOut = (): Promise<string | null> => invoke("bench_out");
export const benchLog = (line: string): Promise<void> => invoke("bench_log", { line });
export const benchExit = (): Promise<void> => invoke("bench_exit");

// The image windows (SIDEREA-248). Every command that changes the arrangement answers the new arrangement.
export const canvasState = (): Promise<CanvasDto> => invoke("canvas_state");
export const setCanvasSize = (width: number, height: number): Promise<CanvasDto> => invoke("set_canvas_size", { width, height });
export const activateWindow = (id: string): Promise<CanvasDto> => invoke("activate_window", { id });
export const closeWindow = (id: string): Promise<CanvasDto> => invoke("close_window", { id });
export const moveWindow = (id: string, x: number, y: number): Promise<CanvasDto> => invoke("move_window", { id, x, y });
export const setWindowFrame = (id: string, x: number, y: number, width: number, height: number): Promise<CanvasDto> =>
  invoke("set_window_frame", { id, x, y, width, height });
export const nudgeWindow = (id: string, dx: number, dy: number, resize: boolean): Promise<CanvasDto> => invoke("nudge_window", { id, dx, dy, resize });
export const toggleRollUp = (id: string): Promise<CanvasDto> => invoke("toggle_roll_up", { id });
export const toggleMaximize = (id: string): Promise<CanvasDto> => invoke("toggle_maximize", { id });
export const minimizeWindow = (id: string): Promise<CanvasDto> => invoke("minimize_window", { id });
export const restoreWindow = (id: string): Promise<CanvasDto> => invoke("restore_window", { id });
export const tileWindows = (): Promise<CanvasDto> => invoke("tile_windows");
export const cascadeWindows = (): Promise<CanvasDto> => invoke("cascade_windows");
export const activateNeighbour = (forward: boolean): Promise<CanvasDto> => invoke("activate_neighbour", { forward });
export const addDesktop = (): Promise<CanvasDto> => invoke("add_desktop");
export const selectDesktop = (index: number): Promise<CanvasDto> => invoke("select_desktop", { index });
/** Removes a desktop; its windows go to the desktop `to`, or are closed without one. */
export const removeDesktop = (index: number, to: number | null): Promise<CanvasDto> => invoke("remove_desktop", { index, to });
export const renameDesktop = (index: number, name: string): Promise<CanvasDto> => invoke("rename_desktop", { index, name });
export const moveWindowToDesktop = (id: string, index: number): Promise<CanvasDto> => invoke("move_window_to_desktop", { id, index });
export const moveWindowToNewDesktop = (id: string): Promise<CanvasDto> => invoke("move_window_to_new_desktop", { id });

export interface DropItemDto {
  kind: "image" | "editProject" | "session";
  path: string;
}
export const classifyDrop = (paths: string[]): Promise<DropItemDto[]> => invoke("classify_drop", { paths });

export interface SavedView extends ViewState {
  id: string;
}
export const saveSession = (path: string, views: SavedView[]): Promise<void> => invoke("save_session", { path, views });
export interface RestoredDto {
  windows: { id: string; document: DocumentDto; view: ViewState }[];
  canvas: CanvasDto;
  failures: string[];
  activeStep: string | null;
}
export const openSession = (path: string): Promise<RestoredDto> => invoke("open_session", { path });

// Comparing windows: compare groups, the blink and the divider of a before/after split (`stack-session`).
export type LinkedView = ViewState;
export interface Follow extends LinkedView {
  id: string;
}
export interface BlinkDto {
  order: string[];
  current: string;
  interval: number;
  isRunning: boolean;
}
export interface GroupDto {
  windows: string[];
  isLinked: boolean;
}
export const compareForm = (ids: string[], lead: LinkedView): Promise<Follow[]> => invoke("compare_form", { ids, lead });
export const compareSet = (from: string, view: LinkedView, current: [string, LinkedView][]): Promise<Follow[]> =>
  invoke("compare_set", { from, view, current });
export const compareLink = (id: string, view: LinkedView, current: [string, LinkedView][]): Promise<Follow[]> =>
  invoke("compare_link", { id, view, current });
export const compareUnlink = (id: string): Promise<void> => invoke("compare_unlink", { id });
export const compareLeave = (id: string): Promise<void> => invoke("compare_leave", { id });
export const compareGroups = (): Promise<GroupDto[]> => invoke("compare_groups");
export const blinkStart = (id: string, interval: number): Promise<BlinkDto | null> => invoke("blink_start", { id, interval });
export const blinkTick = (): Promise<BlinkDto | null> => invoke("blink_tick");
export const blinkToggle = (): Promise<BlinkDto | null> => invoke("blink_toggle");
export const blinkSetInterval = (seconds: number): Promise<BlinkDto | null> => invoke("blink_set_interval", { seconds });
export const blinkStep = (forward: boolean): Promise<BlinkDto | null> => invoke("blink_step", { forward });
export const blinkStop = (): Promise<void> => invoke("blink_stop");
/** Where the divider stands in the area (points from its left edge) and what the badges get; `ComparisonLayout`. */
export interface SplitLayout {
  scaledImageWidth: number;
  lineX: number;
  isLineVisible: boolean;
  currentLeft: number;
  currentWidth: number;
  previewLeft: number;
  previewWidth: number;
  visibleTop: number;
  visibleHeight: number;
}
export const splitStart = (fraction?: number): Promise<number> => invoke("split_start", { fraction: fraction ?? null });
export const splitLayout = (
  viewportWidth: number, viewportHeight: number, imageWidth: number, imageHeight: number, magnification: number, centerX: number, centerY: number, fraction: number,
): Promise<SplitLayout> =>
  invoke("split_layout", { viewportWidth, viewportHeight, imageWidth, imageHeight, magnification, centerX, centerY, fraction });
export const splitDragged = (fraction: number, distance: number, scaledImageWidth: number): Promise<number> =>
  invoke("split_dragged", { fraction, distance, scaledImageWidth });
export const splitMoved = (fraction: number, delta: number): Promise<number> => invoke("split_moved", { fraction, delta });
export const splitKeepVisible = (fraction: number, viewportWidth: number, imageWidth: number, magnification: number, centerX: number, inset: number): Promise<number> =>
  invoke("split_keep_visible", { fraction, viewportWidth, imageWidth, magnification, centerX, inset });

// The system menu, the files the system opens and the window size (SIDEREA-251).
export const setMenu = (menus: Menu[]): Promise<void> => invoke("set_menu", { menus });
/** The files the system asked the app to open while the window was loading; later ones arrive as the event `open-paths`. */
export const takeOpenedPaths = (): Promise<string[]> => invoke("take_opened_paths");
export const quitApp = (): Promise<void> => invoke("quit_app");
/** The least window size for a text size (1 is 100 %), cut to the screen. */
export const setMinimumSize = (scale: number): Promise<void> => invoke("set_minimum_size", { scale });

// Settings, projects, edit projects, snapshots, GraXpert and Siderea Viewer (SIDEREA-250).
/** The cores of this machine: the most the Compute threads setting offers. */
export const computeCores = (): Promise<number> => invoke("compute_cores");
export const homeFolder = (): Promise<string> => invoke("home_folder");
/** The credits of the bundled sky catalogs in a language (SIDEREA-271): one source per line; German for `de`, English otherwise. */
export const aboutCredits = (language: string): Promise<string> => invoke("about_credits", { language });
/** The windows whose image has edits that no export, edit project or session holds. */
export const unsavedWindows = (): Promise<string[]> => invoke("unsaved_windows");
/** Tells Rust which language "System" means (the first language of the window's system the app has); Rust answers with the one it uses now. */
export const setSystemLanguage = (code: string): Promise<string> => invoke("set_system_language", { code });
export const settingsGet = (): Promise<Settings> => invoke("settings_get");
/** Saves the settings (a part of them is enough); the answer is the settings as they were saved, and every window gets `settings-changed`. */
export const settingsSet = (value: Partial<Settings>): Promise<Settings> => invoke("settings_set", { value });
export const settingsOpen = (): Promise<void> => invoke("settings_open");
/** Opens the help window on the page of a topic (SIDEREA-258); Rust chooses the page in the language of the app. */
export const helpOpen = (topic: HelpTopic): Promise<void> => invoke("help_open", { topic });
export const helpAction = (action: "back" | "forward" | "find"): Promise<void> => invoke("help_action", { action });
export const helpWindowState = (): Promise<HelpWindowState> => invoke("help_window_state");

export interface RecentProjectDto {
  path: string;
  name: string;
  lastOpened: number | null;
  /** False when the folder is gone: the entry is dimmed and cannot be opened. */
  available: boolean;
}
export interface ProjectInfo {
  path: string;
  name: string;
}
export const recentProjects = (): Promise<RecentProjectDto[]> => invoke("recent_projects");
export const forgetRecentProject = (path: string): Promise<void> => invoke("forget_recent_project", { path });
export const projectCurrent = (): Promise<ProjectInfo | null> => invoke("project_current");
export const projectNew = (folder: string, name: string): Promise<ProjectInfo> => invoke("project_new", { folder, name });
export const projectOpen = (folder: string): Promise<ProjectInfo> => invoke("project_open", { folder });
/** Save Project As…: copies the open project into a new folder and makes the copy the open project. */
export const projectSaveAs = (folder: string): Promise<ProjectInfo> => invoke("project_save_as", { folder });
export const projectClose = (): Promise<void> => invoke("project_close");
/** Opens the windows the project had when it was last saved; `null` when it saved none. */
export const projectRestore = (): Promise<RestoredDto | null> => invoke("project_restore");
export type SavedWorkspace = "written" | "removed" | "skipped";
export const projectSave = (automatic: boolean, views: SavedView[], activeStep: string): Promise<SavedWorkspace> =>
  invoke("project_save", { automatic, views, activeStep });

export interface EditOpenedDto {
  opened: OpenedDto;
  /** Why not every step replayed; the window opened with the steps before it. */
  failure: string | null;
}
export const editProjectOpen = (path: string): Promise<EditOpenedDto> => invoke("edit_project_open", { path });
export const editProjectSave = (id: string, path: string): Promise<void> => invoke("edit_project_save", { id, path });

export interface SnapshotPlan {
  silentDirectory: string | null;
  directory: string;
  name: string;
  fileExtension: string;
}
export const snapshotPlan = (id: string): Promise<SnapshotPlan> => invoke("snapshot_plan", { id });
export const snapshotExists = (directory: string, name: string, fileExtension: string): Promise<boolean> =>
  invoke("snapshot_exists", { directory, name, fileExtension });
export const snapshotSave = (id: string, directory: string, name: string, openAfter: boolean): Promise<{ path: string; opened: OpenedDto | null }> =>
  invoke("snapshot_save", { id, directory, name, openAfter });

export interface GraxpertStatus {
  path: string | null;
  downloadUrl: string;
}
export const graxpertStatus = (): Promise<GraxpertStatus> => invoke("graxpert_status");
export const graxpertSend = (id: string): Promise<void> => invoke("graxpert_send", { id });
export const graxpertCancel = (id: string): Promise<void> => invoke("graxpert_cancel", { id });
/** What `graxpert-result` carries: the result in a window of its own, or why it could not be taken over. */
export interface GraxpertResult {
  id: string;
  opened: OpenedDto | null;
  error: string | null;
}
export const viewerAvailable = (): Promise<boolean> => invoke("viewer_available");
export const viewerSend = (id: string): Promise<void> => invoke("viewer_send", { id });

export interface WhatsNew {
  version: string;
  date: string;
  entries: { title: string; summary: string }[];
}
export const whatsNewRelease = (language: string | null): Promise<WhatsNew | null> => invoke("whats_new_release", { language });
