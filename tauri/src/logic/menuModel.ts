// The menu bar as data: the same tree makes the system menu of the Mac (sent to Rust) and the menu bar inside the window on Windows and
// Linux. Which item is enabled or checked comes from a `MenuContext`, a plain summary of what the window shows, so every rule is a function
// of that summary and is tested without a window.

import { APP_NAME, t } from "../i18n";
import { commandById, shortcutOf, stepCommandId, type Command } from "./commands";
import type { Platform } from "./platform";
import { accelerator, display } from "./shortcuts";
import { canSyncViews } from "./syncViews";
import { MOVE_GROUPS, type SelectionFacts } from "../frames/logic/selectionMenu";
import { revealKey } from "../frames/logic/reveal";
import type { UndoItem } from "./undoTarget";
import { WORKFLOW_STEPS, type WorkflowStepId } from "./workflow";

/** An item the system provides (Cut, Copy, Services ...): only the Mac menu has them. */
export type PredefinedItem = "services" | "hide" | "hideOthers" | "showAll" | "cut" | "copy" | "paste" | "selectAll" | "minimize" | "zoom" | "fullscreen" | "bringAllToFront";

export type MenuNode =
  | { kind: "command"; id: string; title: string; enabled: boolean; checked?: boolean; accelerator?: string; shortcut?: string }
  | { kind: "separator" }
  | { kind: "predefined"; item: PredefinedItem }
  | { kind: "submenu"; title: string; enabled: boolean; items: MenuNode[] };

export interface Menu {
  title: string;
  /** The Mac gives the Window and Help menus special treatment (the list of windows, the search field). */
  role?: "window" | "help";
  items: MenuNode[];
}

/** What the menu needs to know of the window. */
export interface MenuContext {
  /** An image window is active. */
  hasImage: boolean;
  step: WorkflowStepId;
  /** The inspector of a module is open and nothing runs. */
  canApply: boolean;
  canCopySteps: boolean;
  canPasteSteps: boolean;
  /** The open step has a painted mask, so painting makes sense. */
  canPaint: boolean;
  paintMode: boolean;
  erasing: boolean;
  showMask: boolean;
  /** The image windows are on screen (not a page of a step in their place), and the active one has its pixel crosshair shown. */
  showsImage: boolean;
  crosshair: boolean;
  /** The windows of the shown desktop, minimized ones included. */
  windows: { id: string; title: string; active: boolean; minimized: boolean }[];
  /** A project is open, and the recent ones for the Open Recent menu (`title` is what the item shows). */
  hasProject: boolean;
  /** The open project holds light frames, so Sessions and Calibration has something to compare with flats, darks and bias. */
  hasLights: boolean;
  /** A text field has the focus: the keys of Remove from Project and Open as Image are then the field's. */
  typing: boolean;
  /** The Frames step shows its table (`shown`), and the facts of the frames selected in it, `null` while none is. */
  framesSelection: { shown: boolean; facts: SelectionFacts | null };
  /** A stack of the open project runs: what Clear Project would delete is in use. */
  stackRunning: boolean;
  recents: { title: string; available: boolean }[];
  /** Siderea Viewer can be reached (a Mac with iCloud Drive). */
  viewerAvailable: boolean;
  /** An image of this app waits for GraXpert. */
  waitingForGraxpert: boolean;
  /** The active window can be moved and resized (it is neither minimized nor maximized). */
  canArrange: boolean;
  desktops: { labels: string[]; activeIndex: number; canAdd: boolean };
  /** The active window is in a compare group. */
  compared: boolean;
  linked: boolean;
  blinking: boolean;
  /** What Undo and Redo act on now, with their titles (`logic/undoTarget.ts`). */
  undo: UndoItem;
  redo: UndoItem;
  /** The history strip below the image is shown (View → History). */
  historyShown: boolean;
  /** Sync Views is on: the windows of the desktop follow the active one. */
  syncViews: boolean;
  /** The loupe of the Analyze step: a frame is shown to magnify (`available`), and the loupe is on it (`open`). */
  loupe: { available: boolean; open: boolean };
  /** The Help menu's Back, Forward and Find act on the help window now (`helpKeysActing`), and its history has a page to go to. */
  help: { acts: boolean; canGoBack: boolean; canGoForward: boolean };
  /** The Analyze step shows frames (`available`), whether its playback runs, and whether the shown frame is left out of the stack. */
  frame: { available: boolean; playing: boolean; excluded: boolean };
  /** How the active image window displays its image (SIDEREA-268): the stretch is on, the channels are linked, the image has color channels. */
  display: { autoStretch: boolean; linkedChannels: boolean; colorImage: boolean };
}

export const NO_CONTEXT: MenuContext = {
  hasImage: false, hasProject: false, hasLights: false, stackRunning: false, typing: false, framesSelection: { shown: false, facts: null }, historyShown: true, syncViews: false, loupe: { available: false, open: false }, help: { acts: false, canGoBack: false, canGoForward: false }, recents: [], viewerAvailable: false, waitingForGraxpert: false, step: "linear", canApply: false, canCopySteps: false, canPasteSteps: false, canPaint: false, paintMode: false, erasing: false,
  showMask: true, showsImage: true, crosshair: false, windows: [], canArrange: false, desktops: { labels: ["Desktop 1"], activeIndex: 0, canAdd: true }, compared: false, linked: false, blinking: false,
  frame: { available: false, playing: false, excluded: false },
  display: { autoStretch: false, linkedChannels: true, colorImage: false },
  undo: { target: "image", enabled: false, title: "Undo" }, redo: { target: "image", enabled: false, title: "Redo" },
};

const separator: MenuNode = { kind: "separator" };
const predefined = (item: PredefinedItem): MenuNode => ({ kind: "predefined", item });
/** Quit in the app menu of the Mac. A command of ours and not the system's item: that one sends `terminate:`, which ends the app without the
 * question about unsaved edits (tao does not implement `applicationShouldTerminate`). */
const quitItem = (node: MenuNode): MenuNode => (node.kind === "command" ? { ...node, title: t("Quit %@", APP_NAME) } : node);

/** Whether a command can run now, from the summary. Commands of a later ticket never can. */
function enabledFor(command: Command, context: MenuContext): boolean {
  if (command.planned) return false;
  const visible = context.windows.filter((window) => !window.minimized);
  switch (command.id) {
    case "file.saveProject": case "file.saveProjectAs": case "file.switchProject": return context.hasProject;
    case "file.newStack": case "file.reviewFrames": case "file.addFrames": case "file.addFolders": case "file.manageSessions": case "file.showLogs":
      return context.hasProject;
    case "file.sessionsAndCalibration": return context.hasProject && context.hasLights;
    case "file.clearProject": return context.hasProject && !context.stackRunning;
    case "file.sendToViewer": return context.hasImage && context.viewerAvailable;
    case "image.stopGraxpert": return context.waitingForGraxpert;
    case "edit.undo": return context.undo.enabled;
    case "edit.redo": return context.redo.enabled;
    case "file.closeImage": case "file.saveSession": case "file.exportTiff": case "file.exportPng": case "file.showHeader":
    case "file.saveSnapshot": case "file.saveSnapshotAs": case "file.saveEditProject": case "image.openInGraxpert":
    case "view.zoomIn": case "view.zoomOut": case "view.fit": case "view.actualSize": case "view.showMask":
      return context.hasImage;
    case "view.pixelCrosshair": case "view.autoStretch": return context.hasImage && context.showsImage;
    // Without the stretch there is no curve to link, and a mono image has one channel.
    case "view.linkedChannels": return context.hasImage && context.showsImage && context.display.colorImage && context.display.autoStretch;
    case "frame.previous": case "frame.next": case "frame.play": return context.frame.available;
    case "frame.exclude": return context.frame.available || context.framesSelection.facts !== null;
    case "frame.moveTo.lights": case "frame.moveTo.darks": case "frame.moveTo.flats": case "frame.moveTo.bias": {
      const facts = context.framesSelection.facts;
      return facts !== null && !facts.moveDisabled[command.id.slice("frame.moveTo.".length) as (typeof MOVE_GROUPS)[number]];
    }
    case "frame.openAsImage": return (context.framesSelection.facts?.canOpenAsImage ?? false) && !context.typing;
    case "frame.showInFinder": return (context.framesSelection.facts?.existing.length ?? 0) > 0;
    case "frame.remove": return context.framesSelection.facts !== null && !context.typing;
    case "stack.variants": return context.hasProject;
    case "stack.cancel": return context.stackRunning;
    case "edit.copySteps": return context.canCopySteps;
    case "edit.pasteSteps": return context.canPasteSteps;
    case "view.paintMask": return context.canPaint;
    case "view.eraser": return context.paintMode;
    case "image.applyModule": return context.canApply;
    case "window.tile": case "window.cascade": return visible.length > 0;
    case "window.syncViews": return canSyncViews(visible.length);
    case "help.back": return context.help.acts && context.help.canGoBack;
    case "help.forward": return context.help.acts && context.help.canGoForward;
    case "help.find": return context.help.acts;
    case "view.loupeCenter": return context.loupe.available;
    case "view.loupe.left": case "view.loupe.right": case "view.loupe.up": case "view.loupe.down": return context.loupe.available && context.loupe.open;
    case "window.compare": return context.compared || visible.length >= 2;
    case "window.link": return context.compared;
    case "window.blink": return context.compared;
    case "window.next": case "window.previous": return visible.length >= 2;
    case "window.minimize": return context.hasImage;
    case "window.newDesktop": return context.desktops.canAdd;
    default:
      if (command.id.startsWith("window.move.") || command.id.startsWith("window.resize.")) return context.canArrange;
      return true;
  }
}

function checkedFor(command: Command, context: MenuContext): boolean | undefined {
  if (command.id.startsWith("step.")) return command.id === stepCommandId(context.step);
  switch (command.id) {
    case "view.pixelCrosshair": return context.crosshair;
    case "view.history": return context.historyShown;
    case "window.syncViews": return context.syncViews;
    case "view.showMask": return context.showMask;
    case "view.paintMask": return context.paintMode;
    case "view.eraser": return context.erasing;
    case "view.autoStretch": return context.display.autoStretch;
    case "view.linkedChannels": return context.display.linkedChannels;
    default: return undefined;
  }
}

/** Whether a command can run now in this window; false for an id that is not a command. The key handler asks it for the keys that are only the command's while it can run. */
export function isCommandEnabled(id: string, context: MenuContext): boolean {
  const command = commandById(id);
  return command !== undefined && enabledFor(command, context);
}

/** The file manager of the system, by name, for Show Logs. */
const logsTitle = (platform: Platform): string => (platform === "mac" ? t("Show Logs in Finder") : platform === "windows" ? t("Show Logs in Explorer") : t("Show Logs in Files"));

/** The title a command shows now: the toggles say what they would do. */
function titleFor(command: Command, context: MenuContext, platform: Platform): string {
  switch (command.id) {
    case "file.showLogs": return logsTitle(platform);
    case "window.compare": return context.compared ? t("Stop Comparing") : t(command.title, APP_NAME);
    case "window.link": return context.linked ? t("Unlink Compared Windows") : t(command.title, APP_NAME);
    case "window.blink": return context.blinking ? t("Stop Blinking") : t(command.title, APP_NAME);
    case "frame.play": return context.frame.playing ? t("Pause") : t(command.title);
    case "frame.exclude": {
      const excluded = context.step === "frames" ? (context.framesSelection.facts?.excludesAll ?? false) : context.frame.excluded;
      return excluded ? t("Include in Stack") : t(command.title);
    }
    case "frame.showInFinder": return t(revealKey(platform));
    case "edit.undo": return context.undo.title;
    case "edit.redo": return context.redo.title;
    default: return t(command.title, APP_NAME);
  }
}

function item(id: string, context: MenuContext, platform: Platform): MenuNode {
  const command = commandById(id);
  if (!command) throw new Error(`No command ${id}`);
  const shortcut = shortcutOf(command, platform);
  const checked = checkedFor(command, context);
  return {
    kind: "command", id, title: titleFor(command, context, platform), enabled: enabledFor(command, context),
    ...(checked === undefined ? {} : { checked }),
    ...(shortcut ? { accelerator: accelerator(shortcut), shortcut: display(shortcut, platform) } : {}),
  };
}

/** A command that exists once per window or desktop, so it is not in the table: it has an id of its own and no shortcut. */
const dynamic = (id: string, title: string, enabled: boolean, checked?: boolean): MenuNode => ({
  kind: "command", id, title, enabled, ...(checked === undefined ? {} : { checked }),
});

function windowMenu(context: MenuContext, platform: Platform): MenuNode[] {
  const it = (id: string): MenuNode => item(id, context, platform);
  const other = context.desktops.labels.map((label, index) => ({ label, index })).filter((entry) => entry.index !== context.desktops.activeIndex);
  const moveToDesktop: MenuNode[] = [
    ...other.map((entry) => dynamic(`window.moveToDesktop.${entry.index}`, entry.label, true)),
    dynamic("window.moveToNewDesktop", t("New Desktop"), context.desktops.canAdd),
  ];
  const images: MenuNode[] = context.windows.length === 0
    ? []
    : [separator, ...context.windows.map((window) => dynamic(`window.show.${window.id}`, window.title, true, window.active))];
  const desktops: MenuNode[] = context.desktops.labels.slice(0, 9).map((label, index) => ({
    ...item(`desktop.show.${index + 1}`, context, platform), title: label, checked: index === context.desktops.activeIndex,
  }));
  return [
    ...(platform === "mac" ? [predefined("minimize"), predefined("zoom"), separator] : []),
    it("window.stackQueue"), separator,
    it("window.tile"), it("window.cascade"), it("window.syncViews"),
    separator,
    it("window.compare"), it("window.link"), it("window.blink"),
    separator,
    it("window.next"), it("window.previous"), it("window.minimize"),
    { kind: "submenu", title: t("Move Image Window"), enabled: context.canArrange, items: ["left", "right", "up", "down"].map((side) => it(`window.move.${side}`)) },
    { kind: "submenu", title: t("Resize Image Window"), enabled: context.canArrange, items: ["wider", "narrower", "taller", "shorter"].map((side) => it(`window.resize.${side}`)) },
    { kind: "submenu", title: t("Move Image to Desktop"), enabled: context.hasImage, items: moveToDesktop },
    ...images,
    separator,
    it("window.newDesktop"),
    ...desktops,
    ...(platform === "mac" ? [separator, predefined("bringAllToFront")] : []),
  ];
}

/** The Frame menu: the items for the selected frames in the Frames step (Swift: the table's context menu with keys), else the Analyze step's transport. */
function frameItems(context: MenuContext, platform: Platform): MenuNode[] {
  const it = (id: string): MenuNode => item(id, context, platform);
  if (context.step !== "frames" || !context.framesSelection.shown) {
    return [it("frame.previous"), it("frame.next"), it("frame.play"), separator, it("frame.exclude")];
  }
  if (context.framesSelection.facts === null) return [dynamic("frame.none", t("No Frames Selected"), false)];
  const moveTo: MenuNode = {
    kind: "submenu", title: t("Move to"), enabled: true,
    // Each item is named by its group, so the menu reads "Move to ▸ Darks".
    items: MOVE_GROUPS.map((group) => it(`frame.moveTo.${group}`)),
  };
  return [moveTo, separator, it("frame.exclude"), it("frame.openAsImage"), it("frame.showInFinder"), it("frame.remove")];
}

/** The whole menu bar for a platform. */
export function buildMenuBar(context: MenuContext, platform: Platform): Menu[] {
  const it = (id: string): MenuNode => item(id, context, platform);
  const mac = platform === "mac";
  const app: Menu[] = mac
    ? [{
        title: APP_NAME,
        items: [
          it("app.about"), separator, it("app.settings"), separator, predefined("services"), separator,
          predefined("hide"), predefined("hideOthers"), predefined("showAll"), separator, quitItem(it("app.quit")),
        ],
      }]
    : [];
  const openRecent: MenuNode = {
    kind: "submenu", title: t("Open Recent Project"), enabled: context.recents.length > 0,
    items: context.recents.map((entry, index) => dynamic(`file.openRecent.${index}`, entry.title, entry.available)),
  };
  const file: Menu = {
    title: t("File"),
    items: [
      it("file.openImage"), it("file.openRawSensor"), it("file.openEditProject"), it("file.openSession"), it("file.newStack"), it("file.reviewFrames"), separator,
      it("file.newProject"), it("file.openProject"), openRecent, it("file.switchProject"), it("file.addToStackQueue"), separator,
      it("file.addFrames"), it("file.addFolders"), it("file.sessionsAndCalibration"), it("file.manageSessions"), it("file.clearProject"), it("file.importMasters"), it("file.showLogs"), separator,
      it("file.closeImage"), separator,
      it("file.saveProject"), it("file.saveProjectAs"), it("file.saveSnapshot"), it("file.saveSnapshotAs"), it("file.saveEditProject"), it("file.saveSession"), separator,
      it("file.exportTiff"), it("file.exportPng"), separator,
      it("file.showHeader"),
      ...(mac ? [separator, it("file.sendToViewer")] : []),
      ...(mac ? [] : [separator, it("app.quit")]),
    ],
  };
  const edit: Menu = {
    title: t("Edit"),
    items: [
      it("edit.undo"), it("edit.redo"),
      ...(mac ? [separator, predefined("cut"), predefined("copy"), predefined("paste"), predefined("selectAll")] : []),
      separator, it("edit.copySteps"), it("edit.pasteSteps"),
      ...(mac ? [] : [separator, it("app.settings")]),
    ],
  };
  const view: Menu = {
    title: t("View"),
    items: [
      ...WORKFLOW_STEPS.map((step) => it(stepCommandId(step.id))), it("view.history"), separator,
      it("view.zoomIn"), it("view.zoomOut"), it("view.fit"), it("view.actualSize"), separator,
      it("view.pixelCrosshair"), it("view.showMask"), it("view.paintMask"), it("view.eraser"), separator,
      it("view.loupeCenter"),
      { kind: "submenu", title: t("Move Loupe"), enabled: context.loupe.available && context.loupe.open, items: ["left", "right", "up", "down"].map((side) => it(`view.loupe.${side}`)) },
      separator,
      it("view.autoStretch"), it("view.linkedChannels"),
      ...(mac ? [separator, predefined("fullscreen")] : []),
    ],
  };
  const image: Menu = { title: t("Image"), items: [it("image.applyModule"), separator, it("image.openInGraxpert"), it("image.stopGraxpert")] };
  const frame: Menu = { title: t("Frame"), items: frameItems(context, platform) };
  const stack: Menu = { title: t("menu.stack"), items: [it("stack.variants"), separator, it("stack.cancel")] };
  const window: Menu = { title: t("Window"), role: "window", items: windowMenu(context, platform) };
  const help: Menu = { title: t("Help"), role: "help", items: [it("help.help"), separator, it("help.back"), it("help.forward"), it("help.find"), ...(mac ? [] : [separator, it("app.about")])] };
  return [...app, file, edit, view, image, frame, stack, window, help];
}

/** Every command id a menu bar contains, to check the table against the menu. */
export function commandIdsOf(menus: Menu[]): string[] {
  const ids: string[] = [];
  const walk = (nodes: MenuNode[]): void => {
    for (const node of nodes) {
      if (node.kind === "command") ids.push(node.id);
      else if (node.kind === "submenu") walk(node.items);
    }
  };
  for (const menu of menus) walk(menu.items);
  return ids;
}
