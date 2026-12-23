// The command table: every command of the app with its title and key binding, once. The menu (the system's on the Mac, one in the window
// elsewhere) and the key handler are both made from it, so a shortcut cannot be in one and missing from the other.
//
// The bindings are those of the Swift app (`SidereaApp.swift`), where it has one. Three commands keep a binding the Swift app does not have
// (Open Session and the file header, which it lacks, and the window cycling of the Mac); each is marked below.

import { msg, type MessageKey } from "../i18n";
import { WORKFLOW_STEPS, type WorkflowStepId } from "./workflow";
import type { Platform } from "./platform";
import type { Shortcut } from "./shortcuts";

export interface Command {
  id: string;
  /** The English title, the key of the catalog; `t(command.title, APP_NAME)` is what the menu shows. */
  title: MessageKey;
  /** The binding on the Mac; on Windows and Linux too unless `other` says otherwise. */
  shortcut?: Shortcut;
  /** The binding on Windows and Linux when the Mac one cannot be used there (it needs Command and Control together, or collides). */
  other?: Shortcut;
  /** More bindings that run the command without being shown in the menu. */
  aliases?: readonly Shortcut[];
  /**
   * The key is the command's only while the command is enabled: Option and the arrows also move the pixel crosshair and walk through the
   * words of a text field, so with nothing for the command to do the key goes on to them (the Mac's menu does the same with a disabled item).
   */
  whileEnabled?: boolean;
  /**
   * `"help"`: the key belongs to the help window, not to the main one, so the key handler of the main window never takes it and another
   * command may have the same key there (⌘[ is Previous Frame; Alt+Left is the loupe's).
   */
  scope?: "help";
  /** The feature does not exist in this app yet: the item stays in the menu, disabled, and this is the ticket that brings it. */
  planned?: string;
}

const SHIFT_CMD = { primary: true, shift: true } as const;
const OPTION_CMD = { primary: true, alt: true } as const;

/** The Command key arrows that move and resize an image window (Swift: Window menu). */
const arrow = (key: string, extra: Partial<Shortcut>): Shortcut => ({ key, ...extra });

const STEP_COMMANDS: Command[] = WORKFLOW_STEPS.map((step, index) => ({
  id: `step.${step.id}`,
  title: step.title,
  shortcut: { key: String(index + 1), ...OPTION_CMD },
}));

const DESKTOP_COMMANDS: Command[] = Array.from({ length: 9 }, (_, index) => ({
  id: `desktop.show.${index + 1}`,
  title: msg("Desktop %lld"),
  shortcut: { key: String(index + 1), control: true, alt: true },
  // Ctrl+Alt+number is AltGr+number on a German keyboard.
  other: { key: String(index + 1), primary: true, shift: true },
}));

export const COMMANDS: readonly Command[] = [
  // The app menu
  { id: "app.about", title: msg("About %@") },
  { id: "app.settings", title: msg("Settings…"), shortcut: { key: ",", primary: true } },
  { id: "app.quit", title: msg("Quit"), shortcut: { key: "q", primary: true } },

  // File
  { id: "file.openImage", title: msg("Open Image…"), shortcut: { key: "o", primary: true } },
  // Camera RAW as the undeveloped Bayer mosaic (SIDEREA-265); the Swift menu has no key for it either.
  { id: "file.openRawSensor", title: msg("Open Raw Sensor Data…") },
  // Not in the Swift app, where a session is opened from the Open Session item without a key; kept from the first Tauri version.
  { id: "file.openSession", title: msg("Open Session…"), shortcut: { key: "o", ...SHIFT_CMD } },
  // Edit projects (SIDEREA-250): an image with its history, masks and companion images. The Swift app has both items without a key.
  { id: "file.openEditProject", title: msg("Open Edit Project…") },
  // The open project's steps and frames (SIDEREA-274): the Swift menu has these commands in File as well.
  { id: "file.newStack", title: msg("New Stack…"), shortcut: { key: "n", ...SHIFT_CMD } },
  { id: "file.reviewFrames", title: msg("Review Frames…"), shortcut: { key: "r", ...SHIFT_CMD } },
  { id: "file.newProject", title: msg("New Project…"), shortcut: { key: "n", primary: true, alt: true } },
  { id: "file.openProject", title: msg("Open Project…"), shortcut: { key: "o", primary: true, alt: true } },
  { id: "file.switchProject", title: msg("Switch Project…") },
  // The queue stacks projects one after another while the window stays free (SIDEREA-157, SIDEREA-259); no key in the Swift menu either.
  { id: "file.addToStackQueue", title: msg("Add to Stack Queue…") },
  { id: "file.addFrames", title: msg("Add Frames to Project…"), shortcut: { key: "i", ...SHIFT_CMD } },
  { id: "file.addFolders", title: msg("Add Folders to Project…"), shortcut: { key: "i", primary: true, alt: true, shift: true } },
  { id: "file.sessionsAndCalibration", title: msg("Sessions and Calibration…") },
  { id: "file.manageSessions", title: msg("Manage Sessions…") },
  { id: "file.clearProject", title: msg("Clear Project…") },
  { id: "file.importMasters", title: msg("Import Master Frames…") },
  // The title says Finder, Explorer or Files by the system (`menuModel.ts`).
  { id: "file.showLogs", title: msg("Show Logs in Finder") },
  { id: "file.closeImage", title: msg("Close Image"), shortcut: { key: "w", primary: true } },
  { id: "file.saveProject", title: msg("Save Project"), shortcut: { key: "s", primary: true } },
  // A copy of the project folder under another name, which becomes the open project (SIDEREA-273).
  { id: "file.saveProjectAs", title: msg("Save Project As…"), shortcut: { key: "s", ...SHIFT_CMD } },
  { id: "file.saveSnapshot", title: msg("Save Snapshot"), shortcut: { key: "s", ...OPTION_CMD } },
  { id: "file.saveSnapshotAs", title: msg("Save Snapshot As…"), shortcut: { key: "s", primary: true, alt: true, shift: true } },
  { id: "file.saveEditProject", title: msg("Save Edit Project…") },
  // No key: the first Tauri version had Shift+Command+S, which the Swift app gives to Save Project As (SIDEREA-250).
  { id: "file.saveSession", title: msg("Save Session…") },
  { id: "file.exportTiff", title: msg("Export TIFF (16 bit)…"), shortcut: { key: "e", ...SHIFT_CMD } },
  { id: "file.exportPng", title: msg("Export PNG (16 bit)…") },
  // The Swift app has the item without a key; Command+I is kept from the first Tauri version.
  { id: "file.showHeader", title: msg("Show File Header…"), shortcut: { key: "i", primary: true } },
  // Not in the Swift menu: there the copy goes to iCloud Drive by itself with the finished stacks (the Mirror Results setting).
  { id: "file.sendToViewer", title: msg("Send to Siderea Viewer") },

  // Edit
  { id: "edit.undo", title: msg("Undo"), shortcut: { key: "z", primary: true } },
  { id: "edit.redo", title: msg("Redo"), shortcut: { key: "z", ...SHIFT_CMD } },
  { id: "edit.copySteps", title: msg("Copy Steps…"), shortcut: { key: "c", ...SHIFT_CMD } },
  { id: "edit.pasteSteps", title: msg("Paste Steps"), shortcut: { key: "v", ...SHIFT_CMD } },

  // View
  ...STEP_COMMANDS,
  // The history strip below the image (Swift: View → History); the toolbar button does the same.
  { id: "view.history", title: msg("History"), shortcut: { key: "h", ...SHIFT_CMD } },
  { id: "view.zoomIn", title: msg("Zoom In"), shortcut: { key: "+", primary: true }, aliases: [{ key: "=", primary: true }] },
  { id: "view.zoomOut", title: msg("Zoom Out"), shortcut: { key: "-", primary: true } },
  { id: "view.fit", title: msg("Fit in Window"), shortcut: { key: "0", primary: true } },
  { id: "view.actualSize", title: msg("Actual Size"), shortcut: { key: "1", primary: true } },
  // The values of a pixel without the pointer: Alt and the arrow keys move it in the image area, Escape removes it (`logic/crosshair.ts`).
  { id: "view.pixelCrosshair", title: msg("Pixel Crosshair"), shortcut: { key: "p", ...OPTION_CMD } },
  { id: "view.showMask", title: msg("Show Mask"), shortcut: { key: "k", ...OPTION_CMD } },
  { id: "view.paintMask", title: msg("Paint Mask"), shortcut: { key: "b", ...OPTION_CMD } },
  { id: "view.eraser", title: msg("Eraser"), shortcut: { key: "e", ...OPTION_CMD } },
  // The loupe of the Analyze step: it opens in the middle of the frame, and Option and the arrows move it (Swift: View → Loupe at Center, Move Loupe).
  { id: "view.loupeCenter", title: msg("Loupe at Center"), shortcut: { key: "l", ...OPTION_CMD } },
  { id: "view.loupe.left", title: msg("Left"), shortcut: arrow("ArrowLeft", { alt: true }), whileEnabled: true },
  { id: "view.loupe.right", title: msg("Right"), shortcut: arrow("ArrowRight", { alt: true }), whileEnabled: true },
  { id: "view.loupe.up", title: msg("Up"), shortcut: arrow("ArrowUp", { alt: true }), whileEnabled: true },
  { id: "view.loupe.down", title: msg("Down"), shortcut: arrow("ArrowDown", { alt: true }), whileEnabled: true },
  // What the active image window shows of its data, never the data itself (SIDEREA-268); the "Auto" pill of the window and the Linked
  // Channels switch of the toolbar do the same.
  { id: "view.autoStretch", title: msg("Auto-Stretch"), shortcut: { key: "a", ...SHIFT_CMD } },
  { id: "view.linkedChannels", title: msg("Linked Channels") },

  // Image
  { id: "image.applyModule", title: msg("Apply Module"), shortcut: { key: "Enter", primary: true } },
  { id: "image.openInGraxpert", title: msg("Open in GraXpert"), shortcut: { key: "g", ...OPTION_CMD } },
  { id: "image.stopGraxpert", title: msg("Stop Waiting for GraXpert") },

  // Frame (the Analyze step's transport; the keys without a modifier are the step's own, see `analyze/logic/transport.ts`)
  { id: "frame.previous", title: msg("Previous Frame"), shortcut: { key: "[", primary: true } },
  { id: "frame.next", title: msg("Next Frame"), shortcut: { key: "]", primary: true } },
  { id: "frame.play", title: msg("Play"), shortcut: { key: "p", ...SHIFT_CMD } },
  { id: "frame.exclude", title: msg("Exclude from Stack"), shortcut: { key: "e", primary: true } },

  // Frames step: the table's context menu as menu items with keys, on the selected frames (Swift: the Frame menu in the Frames step).
  { id: "frame.moveTo.lights", title: msg("Lights"), shortcut: { key: "1", primary: true, control: true }, other: { key: "1", primary: true, alt: true, shift: true } },
  { id: "frame.moveTo.darks", title: msg("Darks"), shortcut: { key: "2", primary: true, control: true }, other: { key: "2", primary: true, alt: true, shift: true } },
  { id: "frame.moveTo.flats", title: msg("Flats"), shortcut: { key: "3", primary: true, control: true }, other: { key: "3", primary: true, alt: true, shift: true } },
  { id: "frame.moveTo.bias", title: msg("Bias"), shortcut: { key: "4", primary: true, control: true }, other: { key: "4", primary: true, alt: true, shift: true } },
  { id: "frame.openAsImage", title: msg("Open as Image"), shortcut: { key: "ArrowDown", primary: true } },
  // The title says Finder, Explorer or Files by the system (`menuModel.ts`).
  { id: "frame.showInFinder", title: msg("Show in Finder"), shortcut: { key: "r", primary: true } },
  { id: "frame.remove", title: msg("Remove from Project"), shortcut: { key: "Backspace", primary: true }, other: { key: "Delete", primary: true } },

  // Stack
  { id: "stack.variants", title: msg("Stack Variants…") },
  { id: "stack.cancel", title: msg("Cancel Stack"), shortcut: { key: ".", primary: true } },

  // Window
  { id: "window.stackQueue", title: msg("Stack Queue") },
  { id: "window.tile", title: msg("Tile Windows") },
  { id: "window.cascade", title: msg("Cascade Windows") },
  // Every image window of the desktop follows the zoom and the part of the image of the active one (SIDEREA-275).
  { id: "window.syncViews", title: msg("Sync Views") },
  { id: "window.compare", title: msg("Compare Windows") },
  { id: "window.link", title: msg("Link Compared Windows") },
  { id: "window.blink", title: msg("Blink Compared Images") },
  {
    id: "window.next", title: msg("Next Image Window"), shortcut: arrow("ArrowRight", OPTION_CMD),
    // Command+` of every Mac app that has several windows; kept from the first Tauri version, on every system.
    aliases: [{ key: "`", primary: true }],
  },
  { id: "window.previous", title: msg("Previous Image Window"), shortcut: arrow("ArrowLeft", OPTION_CMD), aliases: [{ key: "`", primary: true, shift: true }] },
  { id: "window.minimize", title: msg("Minimize Image"), shortcut: { key: "m", ...SHIFT_CMD } },
  { id: "window.move.left", title: msg("Left"), shortcut: arrow("ArrowLeft", { primary: true, control: true }), other: arrow("ArrowLeft", { alt: true, shift: true }) },
  { id: "window.move.right", title: msg("Right"), shortcut: arrow("ArrowRight", { primary: true, control: true }), other: arrow("ArrowRight", { alt: true, shift: true }) },
  { id: "window.move.up", title: msg("Up"), shortcut: arrow("ArrowUp", { primary: true, control: true }), other: arrow("ArrowUp", { alt: true, shift: true }) },
  { id: "window.move.down", title: msg("Down"), shortcut: arrow("ArrowDown", { primary: true, control: true }), other: arrow("ArrowDown", { alt: true, shift: true }) },
  {
    id: "window.resize.wider", title: msg("Wider"), shortcut: arrow("ArrowRight", { primary: true, control: true, shift: true }),
    other: arrow("ArrowRight", { primary: true, alt: true, shift: true }),
  },
  {
    id: "window.resize.narrower", title: msg("Narrower"), shortcut: arrow("ArrowLeft", { primary: true, control: true, shift: true }),
    other: arrow("ArrowLeft", { primary: true, alt: true, shift: true }),
  },
  {
    id: "window.resize.taller", title: msg("Taller"), shortcut: arrow("ArrowDown", { primary: true, control: true, shift: true }),
    other: arrow("ArrowDown", { primary: true, alt: true, shift: true }),
  },
  {
    id: "window.resize.shorter", title: msg("Shorter"), shortcut: arrow("ArrowUp", { primary: true, control: true, shift: true }),
    other: arrow("ArrowUp", { primary: true, alt: true, shift: true }),
  },
  { id: "window.newDesktop", title: msg("New Desktop") },
  ...DESKTOP_COMMANDS,

  // Help
  { id: "help.help", title: msg("Siderea Stack Help"), shortcut: { key: "?", primary: true } },
  // The history and the search of the help window (SIDEREA-276); their keys are the help window's own (`scope`).
  { id: "help.back", title: msg("Back"), scope: "help", shortcut: { key: "[", primary: true }, other: arrow("ArrowLeft", { alt: true }) },
  { id: "help.forward", title: msg("Forward"), scope: "help", shortcut: { key: "]", primary: true }, other: arrow("ArrowRight", { alt: true }) },
  { id: "help.find", title: msg("Find…"), scope: "help", shortcut: { key: "f", primary: true } },
];

const BY_ID = new Map(COMMANDS.map((command) => [command.id, command]));

export const commandById = (id: string): Command | undefined => BY_ID.get(id);

/** The shortcut a command has on a platform, or `undefined`. On Windows and Linux the variant of `other` wins. */
export function shortcutOf(command: Command, platform: Platform): Shortcut | undefined {
  return platform === "mac" ? command.shortcut : (command.other ?? command.shortcut);
}

/** Every binding that runs a command on a platform: the shown one first, then the aliases. */
export function bindingsOf(command: Command, platform: Platform): Shortcut[] {
  const shown = shortcutOf(command, platform);
  return [...(shown ? [shown] : []), ...(command.aliases ?? [])];
}

/** The id of the command a step of the workflow has. */
export const stepCommandId = (step: WorkflowStepId): string => `step.${step}`;

/** The commands that stay disabled until the ticket named in `planned` brings them. */
export const plannedCommands = (): Command[] => COMMANDS.filter((command) => command.planned !== undefined);
