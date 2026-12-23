// The commands of the app at run time: what each command of the table (`logic/commands.ts`) does, the summary of the window the menu is
// made from, and the three ways a command is started: a key, the system menu of the Mac, and the menu bar inside the window.

import { listen } from "@tauri-apps/api/event";
import { computed, nextTick, ref, watch } from "vue";
import * as api from "./api";
import { APP_NAME, t } from "./i18n";
import { commandById, shortcutOf } from "./logic/commands";
import { HOME_TOPIC, helpKeysActing, type HelpWindowState } from "./logic/help";
import { helpWindow, openHelp, takeHelpWindow } from "./help";
import { isBrowserKey } from "./logic/browserKeys";
import { nextZoomStop } from "./logic/inputGestures";
import { suppressesContextMenu } from "./logic/contextMenu";
import { DoubleRunGuard, commandForKey } from "./logic/keymap";
import { isPainted } from "./logic/mask";
import { buildMenuBar, isCommandEnabled, type MenuContext } from "./logic/menuModel";
import { detectPlatform, isMac, type Platform } from "./logic/platform";
import { display } from "./logic/shortcuts";
import { undoItem, undoTarget, type UndoInputs } from "./logic/undoTarget";
import { WORKFLOW_STEPS, stepShowsImageWindows, type WorkflowStepId } from "./logic/workflow";
import { activeLayout } from "./logic/canvas";
import { recentMenuTitle } from "./logic/settings";
import {
  newProjectDialog, openEditProjectDialog, quitApp, openInGraxpert, openProject, openProjectDialog, saveEditProjectDialog, saveProject, saveProjectAsDialog, saveSnapshot, sendToViewer,
  stopWaitingForGraxpert, switchProject,
} from "./projectState";
import { moveSelectedTo, openSelectedAsImage, removeSelected, revealSelected, toggleExcludeSelected } from "./frames/projectCommands";
import { askClearProject, addToProject, followProject, importMasterFrames, newStack, openCalibration, openSessionManager, reviewAllFrames, showLogs } from "./frames/projectCommands";
import { frames, redo as redoFrames, refreshSelectionFacts, undo as undoFrames } from "./frames/state";
import type { TransportAction } from "./analyze/logic/transport";
import { analyze, centerLoupe, moveLoupe, refresh as refreshAnalyze, rowOf, runTransport, shownUrl } from "./analyze/state";
import { addFoldersToQueue, cancelRun, isRunning as stackIsRunning, refresh as refreshStack, showQueue, showVariants, stack } from "./stack/state";
import {
  activateNeighbour, activateWindow, addDesktop, cascadeWindows, closeActiveWindow, exportAs, fit, minimizeWindow, moveWindowToDesktop,
  moveWindowToNewDesktop, nudgeWindow, openCopySteps, openDialog, openDropped, openRawSensorDialog, openSessionDialog, pasteSteps, redo, redoPaint, saveSessionAs, selectDesktop,
  setBrush, setPaintMode, showActualSize, showHeader, showStep, state, stepBlink, tileWindows, toggleBlink, toggleBlinkRunning, toggleComparison,
  toggleLink, undo, undoPaint, applySelected, zoomBy, toggleCrosshair, toggleAutoStretch, toggleLinkedChannels, toggleHistory, toggleSyncViews,
} from "./state";

export const platform: Platform = detectPlatform(navigator.userAgent);

/** The shortcut of a command as text for a tooltip ("⌘O" or "Ctrl+O"), or an empty text. */
export function shortcutText(id: string): string {
  const command = commandById(id);
  const shortcut = command ? shortcutOf(command, platform) : undefined;
  return shortcut ? display(shortcut, platform) : "";
}

/** "Open Image… (⌘O)": a title with the shortcut of its command. */
export const withShortcut = (title: string, id: string): string => {
  const text = shortcutText(id);
  return text ? `${title} (${text})` : title;
};

/** A text field has the focus: Undo and Redo are then the field's, and the menu says so (the Swift app does the same through the first responder). */
const typing = ref(false);

/** What Undo and Redo can choose from right now (`logic/undoTarget.ts`). */
function undoInputs(typingNow: boolean): UndoInputs {
  const snapshot = frames.snapshot;
  const session = state.session;
  return {
    typing: typingNow,
    step: state.step,
    // The two windows that edit sessions and calibration, and the variants of the Stack step, work on the project whatever step is shown.
    projectDialogOpen: frames.calibrationOpen || frames.sessionsOpen !== null || stack.dialog === "variants",
    paintMode: state.paintMode,
    project: snapshot.open
      ? { canUndo: snapshot.canUndo, canRedo: snapshot.canRedo, undoName: snapshot.undoName, redoName: snapshot.redoName }
      : null,
    paint: session ? { canUndo: session.paint.canUndo, canRedo: session.paint.canRedo } : null,
    image: session ? { canUndo: session.canUndo && !state.busy, canRedo: session.canRedo && !state.busy } : null,
  };
}

/** The Frame menu works in the Analyze step while the table has frames (Swift: the step's transport commands). */
const analyzeShowsFrames = (): boolean => state.step === "analyze" && state.project !== null && analyze.rows.length > 0;

/** What the menu needs of the window right now. Reads reactive state, so a `computed` or a `watch` over it follows the window. */
export function menuContext(): MenuContext {
  const layout = activeLayout(state.canvas);
  const active = layout.windows.find((window) => window.id === state.activeId);
  const group = state.activeId ? state.groups.find((entry) => entry.windows.includes(state.activeId ?? "")) : undefined;
  return {
    hasImage: state.doc !== null,
    hasProject: state.project !== null,
    hasLights: frames.snapshot.open && frames.snapshot.hasLights,
    stackRunning: stackIsRunning(),
    typing: typing.value,
    framesSelection: { shown: state.step === "frames" && state.project !== null && frames.page === "frames" && frames.snapshot.open, facts: frames.selectionFacts },
    recents: state.recents.map((entry) => ({ title: recentMenuTitle(entry, state.home), available: entry.available })),
    viewerAvailable: state.viewerAvailable,
    waitingForGraxpert: state.waitingForGraxpert.length > 0,
    step: state.step,
    canApply: state.selectedId !== null && !state.busy,
    canCopySteps: (state.session?.active ?? 0) > 0 && !state.busy,
    canPasteSteps: state.clipboardLength > 0 && state.doc !== null && !state.busy,
    canPaint: state.selectedId !== null && isPainted(state.mask.kind),
    paintMode: state.paintMode,
    erasing: state.brush.mode === "erase",
    showMask: state.showMask,
    showsImage: stepShowsImageWindows(state.step, state.project !== null),
    crosshair: state.crosshair !== null,
    windows: layout.windows.map((window) => ({
      id: window.id, title: state.windows[window.id]?.doc.name ?? t("Untitled"), active: window.id === state.activeId, minimized: window.isMinimized,
    })),
    canArrange: active !== undefined && !active.isMinimized && active.state === "normal",
    desktops: { labels: [...state.canvas.labels], activeIndex: state.canvas.activeIndex, canAdd: state.canvas.canAdd },
    compared: group !== undefined,
    linked: group?.isLinked ?? false,
    blinking: state.blink !== null,
    historyShown: state.historyShown,
    syncViews: state.syncViews,
    loupe: { available: state.step === "analyze" && analyze.loupeAvailable, open: analyze.loupe !== null },
    help: { acts: helpKeysActing(platform, helpWindow), canGoBack: helpWindow.canGoBack, canGoForward: helpWindow.canGoForward },
    // On the Mac ⌘[ and ⌘] are the help window's while it has the keys, so the Frame menu gives them up meanwhile.
    frame: { available: analyzeShowsFrames() && !(platform === "mac" && helpWindow.open && helpWindow.focused), playing: analyze.playing, excluded: rowOf(shownUrl() ?? "")?.isExcluded ?? false },
    display: {
      autoStretch: state.doc?.autoStretch ?? false, linkedChannels: state.doc?.linkedChannels ?? true, colorImage: (state.doc?.channels ?? 0) === 3,
    },
    undo: undoItem(undoInputs(typing.value), false),
    redo: undoItem(undoInputs(typing.value), true),
  };
}

/** The menu bar as the window shows it now (the Mac's goes to the system, the others draw it). */
export const menuBar = computed(() => buildMenuBar(menuContext(), platform));

// MARK: What the commands do

/** Whether a text field has the focus: Undo, Redo and the keys of the text are then the field's. */
function textFieldIn(target: EventTarget | null): boolean {
  if (target instanceof HTMLTextAreaElement) return true;
  if (target instanceof HTMLInputElement) return ["text", "search", "number", "email", "url", "password"].includes(target.type);
  return target instanceof HTMLElement && target.isContentEditable;
}

/**
 * Undo and Redo act on what the person is looking at (`undoTarget`): the text of a field with the focus, the project in the Frames, Analyze
 * and Stack steps and while its dialogs are open, the strokes of the mask in paint mode, else the image's steps. Nothing to undo does nothing.
 */
async function undoOrText(redoIt: boolean): Promise<void> {
  const inputs = undoInputs(textFieldIn(document.activeElement));
  if (undoTarget(inputs) === "text") {
    document.execCommand(redoIt ? "redo" : "undo");
    return;
  }
  const item = undoItem(inputs, redoIt);
  if (!item.enabled) return;
  switch (item.target) {
    case "project":
      await (redoIt ? redoFrames() : undoFrames());
      // Analyze and Stack read the project themselves: what they show follows the edit that was taken back.
      if (state.step === "analyze") await refreshAnalyze();
      else if (state.step === "stack") await refreshStack();
      break;
    case "paint": await (redoIt ? redoPaint() : undoPaint()); break;
    default: await (redoIt ? redo() : undo());
  }
}

/** One step up or down the zoom ladder, around the middle of the area. */
function zoomStep(zoomIn: boolean): void {
  const window = state.windows[state.activeId ?? ""];
  if (!window) return;
  const stop = nextZoomStop(window.view.scale, zoomIn);
  if (stop !== null) zoomBy(stop / window.view.scale, window.box.w / 2, window.box.h / 2);
}

const nudge = (dx: number, dy: number, resize: boolean) => (): Promise<void> | void => (state.activeId ? nudgeWindow(state.activeId, dx, dy, resize) : undefined);
const STEP = 10;

function showAbout(): void {
  state.aboutOpen = true;
}

const transport = (action: TransportAction) => (): void => {
  if (analyzeShowsFrames()) runTransport(action);
};

/** Shows or hides the pixel crosshair of the active window; a shown one takes the keyboard focus, so Alt and the arrow keys move it. */
async function showCrosshairFromMenu(): Promise<void> {
  const id = state.activeId;
  if (!id || !stepShowsImageWindows(state.step, state.project !== null)) return;
  toggleCrosshair(id);
  if (!state.crosshair) return;
  await nextTick();
  document.querySelector<HTMLElement>(`[data-image-area="${CSS.escape(id)}"]`)?.focus();
}

const ACTIONS: Record<string, () => Promise<void> | void> = {
  "view.history": toggleHistory,
  "view.loupeCenter": centerLoupe,
  "view.loupe.left": () => moveLoupe(-1, 0),
  "view.loupe.right": () => moveLoupe(1, 0),
  "view.loupe.up": () => moveLoupe(0, -1),
  "view.loupe.down": () => moveLoupe(0, 1),
  "window.syncViews": toggleSyncViews,
  "app.about": showAbout,
  "app.quit": () => quitApp(),
  "file.openImage": openDialog,
  "file.openRawSensor": openRawSensorDialog,
  "file.openSession": openSessionDialog,
  "file.openEditProject": openEditProjectDialog,
  "file.newProject": newProjectDialog,
  "file.openProject": openProjectDialog,
  "file.switchProject": switchProject,
  "file.addToStackQueue": addFoldersToQueue,
  "file.newStack": newStack,
  "file.reviewFrames": reviewAllFrames,
  "file.addFrames": () => addToProject(false),
  "file.addFolders": () => addToProject(true),
  "file.sessionsAndCalibration": openCalibration,
  "file.manageSessions": openSessionManager,
  "file.clearProject": askClearProject,
  "file.importMasters": importMasterFrames,
  "file.showLogs": showLogs,
  "window.stackQueue": showQueue,
  "file.saveProject": () => saveProject(false),
  "file.saveProjectAs": saveProjectAsDialog,
  "file.saveSnapshot": () => saveSnapshot(false),
  "file.saveSnapshotAs": () => saveSnapshot(true),
  "file.saveEditProject": saveEditProjectDialog,
  "file.sendToViewer": sendToViewer,
  "image.openInGraxpert": openInGraxpert,
  "image.stopGraxpert": stopWaitingForGraxpert,
  "app.settings": () => api.settingsOpen(),
  "help.help": () => openHelp(HOME_TOPIC),
  "help.back": () => api.helpAction("back"),
  "help.forward": () => api.helpAction("forward"),
  "help.find": () => api.helpAction("find"),
  "file.closeImage": closeActiveWindow,
  "file.saveSession": saveSessionAs,
  "file.exportTiff": () => exportAs("tiff16"),
  "file.exportPng": () => exportAs("png16"),
  "file.showHeader": showHeader,
  "edit.undo": () => undoOrText(false),
  "edit.redo": () => undoOrText(true),
  "edit.copySteps": () => openCopySteps(),
  "edit.pasteSteps": pasteSteps,
  "view.zoomIn": () => zoomStep(true),
  "view.zoomOut": () => zoomStep(false),
  "view.fit": () => fit(),
  "view.actualSize": () => showActualSize(),
  "view.pixelCrosshair": showCrosshairFromMenu,
  "view.showMask": () => {
    state.showMask = !state.showMask;
  },
  "view.paintMask": () => setPaintMode(!state.paintMode),
  "view.eraser": () => setBrush({ ...state.brush, mode: state.brush.mode === "erase" ? "paint" : "erase" }),
  "view.autoStretch": () => toggleAutoStretch(),
  "view.linkedChannels": () => toggleLinkedChannels(),
  "image.applyModule": applySelected,
  "frame.previous": transport("previous"),
  "frame.next": transport("next"),
  "frame.play": transport("togglePlay"),
  // One key for both steps: the frame shown in Analyze, the frames selected in Frames.
  "frame.exclude": () => (state.step === "frames" ? toggleExcludeSelected() : transport("toggleExclude")()),
  "frame.moveTo.lights": () => moveSelectedTo("lights"),
  "frame.moveTo.darks": () => moveSelectedTo("darks"),
  "frame.moveTo.flats": () => moveSelectedTo("flats"),
  "frame.moveTo.bias": () => moveSelectedTo("bias"),
  "frame.openAsImage": openSelectedAsImage,
  "frame.showInFinder": revealSelected,
  "frame.remove": removeSelected,
  "stack.variants": showVariants,
  "stack.cancel": cancelRun,
  "window.tile": tileWindows,
  "window.cascade": cascadeWindows,
  "window.compare": toggleComparison,
  "window.link": () => toggleLink(),
  "window.blink": () => toggleBlink(),
  "window.next": () => activateNeighbour(true),
  "window.previous": () => activateNeighbour(false),
  "window.minimize": () => (state.activeId ? minimizeWindow(state.activeId) : undefined),
  "window.move.left": nudge(-STEP, 0, false),
  "window.move.right": nudge(STEP, 0, false),
  "window.move.up": nudge(0, -STEP, false),
  "window.move.down": nudge(0, STEP, false),
  "window.resize.wider": nudge(STEP, 0, true),
  "window.resize.narrower": nudge(-STEP, 0, true),
  "window.resize.taller": nudge(0, STEP, true),
  "window.resize.shorter": nudge(0, -STEP, true),
  "window.newDesktop": addDesktop,
  "window.moveToNewDesktop": () => (state.activeId ? moveWindowToNewDesktop(state.activeId) : undefined),
};
for (const step of WORKFLOW_STEPS) ACTIONS[`step.${step.id}`] = () => showStep(step.id as WorkflowStepId);

/** The commands that exist once per window or desktop: their ids carry the window or the desktop. */
function dynamicAction(id: string): (() => Promise<void> | void) | undefined {
  const [, kind, rest] = /^(window\.show|window\.moveToDesktop|desktop\.show|file\.openRecent)\.(.+)$/.exec(id) ?? [];
  if (!kind || !rest) return undefined;
  if (kind === "file.openRecent") {
    const entry = state.recents[Number(rest)];
    return entry?.available ? () => openProject(entry.path) : undefined;
  }
  if (kind === "window.show") return () => activateWindow(rest);
  if (kind === "window.moveToDesktop") return () => (state.activeId ? moveWindowToDesktop(state.activeId, Number(rest)) : undefined);
  return () => selectDesktop(Number(rest) - 1);
}

const guard = new DoubleRunGuard();

/** Runs a command from a key or from a menu. A command of a later ticket says which one brings it. */
export async function runCommand(id: string, source: "key" | "menu"): Promise<void> {
  if (!guard.accept(source, id, performance.now())) return;
  const command = commandById(id);
  if (command?.planned) {
    state.notice = t("%@ comes with %@.", t(command.title, APP_NAME).replace("…", ""), command.planned === "a later ticket" ? t("a later ticket") : command.planned);
    return;
  }
  const action = ACTIONS[id] ?? dynamicAction(id);
  if (!action) return;
  try {
    await action();
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

// MARK: Keys, menu and files from outside

/** While a blink runs, Space holds it and the arrows step through the images. */
function blinkKey(event: KeyboardEvent): boolean {
  if (!state.blink || event.metaKey || event.ctrlKey || event.altKey || textFieldIn(event.target) || event.target instanceof HTMLSelectElement) return false;
  if (event.code === "Space") void toggleBlinkRunning();
  else if (event.key === "ArrowRight") void stepBlink(true);
  else if (event.key === "ArrowLeft") void stepBlink(false);
  else return false;
  return true;
}

function onKeyDown(event: KeyboardEvent): void {
  if (blinkKey(event)) {
    event.preventDefault();
    return;
  }
  // The Option arrows are the loupe's only while there is a loupe to move; else they are the crosshair's or the text field's.
  const id = commandForKey(event, platform, textFieldIn(event.target), (command) => isCommandEnabled(command, menuContext()));
  if (id) {
    event.preventDefault();
    void runCommand(id, "key");
    return;
  }
  // The release build is an app, not a web page: reload, find, print, page zoom and the developer tools do nothing. A development run keeps them.
  if (import.meta.env.PROD && isBrowserKey(event, platform)) event.preventDefault();
}

/** No page menu (Back, Reload, Inspect) in the release build. */
function onContextMenu(event: MouseEvent): void {
  // A text field keeps the system's menu (Cut, Copy, Paste, Select All); the page menu has nothing for it.
  if (suppressesContextMenu(textFieldIn(event.target), import.meta.env.PROD)) event.preventDefault();
}

let stops: (() => void)[] = [];

/** Starts the keys, the system menu of the Mac and the files the system opens. Called once, when the window is up. */
export async function startCommands(): Promise<void> {
  window.addEventListener("keydown", onKeyDown);
  window.addEventListener("contextmenu", onContextMenu);
  const trackTyping = (): void => {
    typing.value = textFieldIn(document.activeElement);
  };
  window.addEventListener("focusin", trackTyping);
  window.addEventListener("focusout", trackTyping);
  stops.push(
    () => window.removeEventListener("keydown", onKeyDown),
    () => window.removeEventListener("contextmenu", onContextMenu),
    () => window.removeEventListener("focusin", trackTyping),
    () => window.removeEventListener("focusout", trackTyping),
  );
  try {
    stops.push(await listen<string>("menu-command", (event) => void runCommand(event.payload, "menu")));
    // The listener is there before the files that waited are asked for, so none is lost between the two.
    stops.push(await listen<HelpWindowState>("help-state", (event) => takeHelpWindow(event.payload)));
    takeHelpWindow(await api.helpWindowState());
    stops.push(await listen<string[]>("open-paths", (event) => void openDropped(event.payload)));
    const waiting = await api.takeOpenedPaths();
    if (waiting.length > 0) void openDropped(waiting);
  } catch {
    // Not running inside Tauri.
  }
  // The menu enables Sessions and Calibration by what the project holds, in whichever step the project was opened.
  stops.push(watch(() => state.project?.path ?? null, (path) => void (path && followProject()), { immediate: true }));
  // The Frame menu of the Frames step acts on the selected frames; what the selection allows comes from Rust, asked again when it changes.
  stops.push(
    watch(
      () => [state.step, frames.page, frames.selection, frames.snapshot.revision, frames.snapshot.open] as const,
      ([step, page]) => {
        if (step === "frames" && page === "frames") void refreshSelectionFacts();
        else frames.selectionFacts = null;
      },
      { immediate: true },
    ),
  );
  if (isMac(platform)) {
    // The system menu follows the window: it is sent again when something it shows changed (one message, built in Rust).
    let timer: number | undefined;
    stops.push(
      watch(
        () => JSON.stringify(menuBar.value),
        (json) => {
          window.clearTimeout(timer);
          timer = window.setTimeout(() => void api.setMenu(JSON.parse(json) as ReturnType<typeof buildMenuBar>).catch((error) => (state.error = api.errorText(error))), 30);
        },
        { immediate: true },
      ),
    );
  }
}

export function stopCommands(): void {
  for (const stop of stops) stop();
  stops = [];
}
