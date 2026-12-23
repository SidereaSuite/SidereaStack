import { describe, expect, it } from "vitest";
import { undoItem, undoTarget, type UndoInputs } from "./undoTarget";

const base: UndoInputs = {
  typing: false,
  step: "linear",
  projectDialogOpen: false,
  paintMode: false,
  project: { canUndo: true, canRedo: true, undoName: "Exclude Frames", redoName: "Rename Session" },
  paint: { canUndo: true, canRedo: true },
  image: { canUndo: true, canRedo: true },
};
const with_ = (change: Partial<UndoInputs>): UndoInputs => ({ ...base, ...change });

describe("undoTarget", () => {
  it("is the image in the steps that show it", () => {
    for (const step of ["linear", "stretch", "finish", "export"] as const) expect(undoTarget(with_({ step }))).toBe("image");
  });
  it("is the project in Frames, Analyze and Stack", () => {
    for (const step of ["frames", "analyze", "stack"] as const) expect(undoTarget(with_({ step }))).toBe("project");
  });
  it("is the project while a project dialog is open, even over an image step", () => {
    expect(undoTarget(with_({ projectDialogOpen: true }))).toBe("project");
  });
  it("is the strokes of the mask in paint mode", () => {
    expect(undoTarget(with_({ paintMode: true }))).toBe("paint");
  });
  it("is the project, not the strokes, when a project step hides the image in paint mode", () => {
    expect(undoTarget(with_({ paintMode: true, step: "analyze" }))).toBe("project");
  });
  it("is the text while a field has the focus, whatever else is open", () => {
    expect(undoTarget(with_({ typing: true }))).toBe("text");
    expect(undoTarget(with_({ typing: true, step: "stack", paintMode: true, projectDialogOpen: true }))).toBe("text");
  });
});

describe("undoItem", () => {
  it("names the project edit and is enabled when there is one", () => {
    expect(undoItem(with_({ step: "frames" }), false)).toEqual({ target: "project", enabled: true, title: "Undo Exclude Frames" });
    expect(undoItem(with_({ step: "frames" }), true)).toEqual({ target: "project", enabled: true, title: "Redo Rename Session" });
  });
  it("is plain and disabled when the project has nothing to undo or redo", () => {
    const project = { canUndo: false, canRedo: false, undoName: null, redoName: null };
    expect(undoItem(with_({ step: "analyze", project }), false)).toEqual({ target: "project", enabled: false, title: "Undo" });
    expect(undoItem(with_({ step: "analyze", project }), true)).toEqual({ target: "project", enabled: false, title: "Redo" });
  });
  it("is disabled in a project step without an open project", () => {
    expect(undoItem(with_({ step: "stack", project: null }), false).enabled).toBe(false);
  });
  it("is the project's in a dialog, with the project's name", () => {
    expect(undoItem(with_({ projectDialogOpen: true }), false)).toEqual({ target: "project", enabled: true, title: "Undo Exclude Frames" });
  });
  it("says Mask Edit in paint mode and follows the strokes", () => {
    expect(undoItem(with_({ paintMode: true }), false)).toEqual({ target: "paint", enabled: true, title: "Undo Mask Edit" });
    expect(undoItem(with_({ paintMode: true, paint: { canUndo: false, canRedo: true } }), false).enabled).toBe(false);
    expect(undoItem(with_({ paintMode: true, paint: { canUndo: false, canRedo: true } }), true)).toEqual({ target: "paint", enabled: true, title: "Redo Mask Edit" });
  });
  it("paint mode does not look at the image history", () => {
    expect(undoItem(with_({ paintMode: true, paint: { canUndo: false, canRedo: false }, image: { canUndo: true, canRedo: true } }), false).enabled).toBe(false);
  });
  it("is plain and follows the image history in the image steps", () => {
    expect(undoItem(with_({ image: { canUndo: true, canRedo: false } }), false)).toEqual({ target: "image", enabled: true, title: "Undo" });
    expect(undoItem(with_({ image: { canUndo: true, canRedo: false } }), true)).toEqual({ target: "image", enabled: false, title: "Redo" });
    expect(undoItem(with_({ image: null }), false).enabled).toBe(false);
  });
  it("does not follow the image history in a project step", () => {
    expect(undoItem(with_({ step: "stack", project: null, image: { canUndo: true, canRedo: true } }), false).enabled).toBe(false);
  });
  it("is always enabled for the text of a field", () => {
    expect(undoItem(with_({ typing: true, image: null, project: null }), false)).toEqual({ target: "text", enabled: true, title: "Undo" });
  });
});
