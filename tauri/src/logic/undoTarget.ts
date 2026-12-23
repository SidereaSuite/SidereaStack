// What Undo and Redo act on. Several histories exist side by side (the text of a field, the project's edits, the strokes of a painted mask,
// the steps of the image); the Swift app (`undoesProject`, `undoesMaskPainting` in `SidereaApp.swift` and `Workspace.swift`) picks the
// one the person is looking at. This is the same choice as a function of a plain summary, so it is tested without a window.

import { t } from "../i18n";
import type { WorkflowStepId } from "./workflow";

export type UndoTarget = "text" | "project" | "paint" | "image";

/** What one history can do now. */
export interface HistoryOffer {
  canUndo: boolean;
  canRedo: boolean;
}

export interface ProjectHistoryOffer extends HistoryOffer {
  undoName: string | null;
  redoName: string | null;
}

export interface UndoInputs {
  /** A text field has the focus: its typing is undone first. */
  typing: boolean;
  step: WorkflowStepId;
  /** The Sessions and Calibration, Manage Sessions or Stack Variants dialog is open: they edit the project, whatever the step. */
  projectDialogOpen: boolean;
  /** Paint on the image is on. */
  paintMode: boolean;
  /** `null` while no project is open. */
  project: ProjectHistoryOffer | null;
  /** `null` while there is no image. */
  paint: HistoryOffer | null;
  image: HistoryOffer | null;
}

/** The menu item as it shows: its title and whether it can run. */
export interface UndoItem {
  target: UndoTarget;
  enabled: boolean;
  title: string;
}

/** The steps that show the image windows; the other three show their own views of the project. */
const showsImage = (step: WorkflowStepId): boolean => step === "linear" || step === "stretch" || step === "finish" || step === "export";

export function undoTarget(inputs: UndoInputs): UndoTarget {
  if (inputs.typing) return "text";
  if (inputs.projectDialogOpen || !showsImage(inputs.step)) return "project";
  if (inputs.paintMode) return "paint";
  return "image";
}

/** The Undo item (`redo` false) or the Redo item. The text of a field is not known to the menu, so it asks with `typing` false. */
export function undoItem(inputs: UndoInputs, redo: boolean): UndoItem {
  const target = undoTarget(inputs);
  const plain = redo ? t("Redo") : t("Undo");
  const named = (name: string): string => (redo ? t("Redo %@", name) : t("Undo %@", name));
  switch (target) {
    case "text":
      return { target, enabled: true, title: plain };
    case "project": {
      const offer = inputs.project;
      const name = redo ? offer?.redoName : offer?.undoName;
      return { target, enabled: (redo ? offer?.canRedo : offer?.canUndo) === true, title: name ? named(name) : plain };
    }
    case "paint": {
      const offer = inputs.paint;
      return { target, enabled: (redo ? offer?.canRedo : offer?.canUndo) === true, title: named(t("Mask Edit")) };
    }
    case "image": {
      const offer = inputs.image;
      return { target, enabled: (redo ? offer?.canRedo : offer?.canUndo) === true, title: plain };
    }
  }
}
