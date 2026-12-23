// The history strip: the original and one entry per applied step. The session core (`stack-session`) owns the history; this only
// turns its snapshot into what the strip draws.

import { t } from "../i18n";

export interface HistoryEntryInfo {
  id: number;
  moduleId: string;
  moduleName: string;
  note: string | null;
}

/** The part of the session snapshot the window reads (`stack_session::SessionSnapshot`, camelCase). */
export interface SessionSnapshot {
  revision: number;
  hasImage: boolean;
  history: HistoryEntryInfo[];
  /** How many entries are applied; 0 is the original. */
  active: number;
  canUndo: boolean;
  canRedo: boolean;
  running: { kind: string; moduleId: string } | null;
  lastError: string | null;
  preview: { status: "idle" | "running" | "ready" | "failed"; error: string | null; hasPicture: boolean; revision: number };
  /** The before/after toggle: the preview shows the image as it is. */
  showsBefore: boolean;
  paint: PaintInfo;
}

/** The painted mask of the open image and its undo, without a pixel (`stack_session::PaintInfo`). */
export interface PaintInfo {
  hasMask: boolean;
  revision: number | null;
  isStroking: boolean;
  canUndo: boolean;
  canRedo: boolean;
  /** What undo and redo would take back: `paint`, `erase`, `fill` or `clear`. */
  undoKind: string | null;
  redoKind: string | null;
  edited: boolean;
}

export interface StripItem {
  /** The position to jump to: 0 is the original. */
  position: number;
  label: string;
  /** The module's icon name; the original has the image icon. */
  icon: string;
  /** What the module said about how it ran (the history tooltip), if anything. */
  note: string | null;
  state: "applied" | "current" | "undone";
}

/** The entries of the strip: the original and one per step. `iconOf` gives the icon name of a module id. */
export function stripItems(
  snapshot: SessionSnapshot,
  iconOf: (moduleId: string) => string = () => "history",
  nameOf: (moduleId: string, recorded: string) => string = (_id, recorded) => recorded,
): StripItem[] {
  const items: StripItem[] = [{ position: 0, label: t("Original"), icon: "image", note: null, state: snapshot.active === 0 ? "current" : "applied" }];
  snapshot.history.forEach((entry, index) => {
    const position = index + 1;
    items.push({
      position,
      label: nameOf(entry.moduleId, entry.moduleName),
      icon: iconOf(entry.moduleId),
      note: entry.note,
      state: position === snapshot.active ? "current" : position < snapshot.active ? "applied" : "undone",
    });
  });
  return items;
}

/** One applied step as the Copy Steps dialog lists it (`CopyableStepDto`). */
export interface CopyableStep {
  /** 1 is the first applied step. */
  position: number;
  moduleName: string;
  note: string | null;
  copyable: boolean;
}

/** The positions ticked when the dialog opens: every copyable step up to and including `upTo` (a click on a history entry), or all of them. */
export function preselected(steps: readonly CopyableStep[], upTo?: number): number[] {
  return steps.filter((step) => step.copyable && (upTo === undefined || step.position <= upTo)).map((step) => step.position);
}

/** The ticked positions after a click on the check mark of `position`; a step that cannot be copied stays unticked. */
export function toggled(steps: readonly CopyableStep[], selected: readonly number[], position: number): number[] {
  const step = steps.find((candidate) => candidate.position === position);
  if (!step?.copyable) return [...selected];
  const next = selected.includes(position) ? selected.filter((entry) => entry !== position) : [...selected, position];
  return next.sort((a, b) => a - b);
}

/** Whether the history strip is shown, from what was stored: it is, unless the stored choice is "false". */
export const historyShownFrom = (stored: string | null): boolean => stored !== "false";
