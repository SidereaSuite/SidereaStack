import { describe, expect, it } from "vitest";
import { historyShownFrom, preselected, stripItems, toggled, type CopyableStep, type SessionSnapshot } from "./history";

const snapshot = (active: number, names: string[]): SessionSnapshot => ({
  revision: 1,
  hasImage: true,
  history: names.map((moduleName, id) => ({ id, moduleId: `builtin.${moduleName}`, moduleName, note: null })),
  active,
  canUndo: active > 0,
  canRedo: active < names.length,
  running: null,
  lastError: null,
  preview: { status: "idle", error: null, hasPicture: false, revision: 0 },
  showsBefore: false,
  paint: { hasMask: false, revision: null, isStroking: false, canUndo: false, canRedo: false, undoKind: null, redoKind: null, edited: false },
});

describe("stripItems", () => {
  it("lists the original first", () => {
    expect(stripItems(snapshot(0, []))).toEqual([{ position: 0, label: "Original", icon: "image", note: null, state: "current" }]);
  });
  it("marks the newest entry current after an apply", () => {
    expect(stripItems(snapshot(1, ["Histogram Stretch"])).map((item) => item.state)).toEqual(["applied", "current"]);
  });
  it("marks the entries behind the active one as undone after an undo", () => {
    const items = stripItems(snapshot(1, ["A", "B", "C"]));
    expect(items.map((item) => item.state)).toEqual(["applied", "current", "undone", "undone"]);
    expect(items.map((item) => item.position)).toEqual([0, 1, 2, 3]);
  });
});

describe("the icon of an entry", () => {
  it("is the icon of its module, and the original has the image icon", () => {
    const items = stripItems(snapshot(1, ["crop"]), (moduleId) => (moduleId === "builtin.crop" ? "crop" : "history"));
    expect(items.map((item) => item.icon)).toEqual(["image", "crop"]);
  });
});

describe("Copy Steps", () => {
  const steps: CopyableStep[] = [
    { position: 1, moduleName: "Crop", note: null, copyable: true },
    { position: 2, moduleName: "Combine", note: null, copyable: false },
    { position: 3, moduleName: "Stretch", note: null, copyable: true },
  ];
  it("ticks every copyable step when it opens from the menu", () => {
    expect(preselected(steps)).toEqual([1, 3]);
  });
  it("ticks the steps up to and including the entry it was opened from", () => {
    expect(preselected(steps, 2)).toEqual([1]);
    expect(preselected(steps, 3)).toEqual([1, 3]);
  });
  it("toggles a check mark and keeps the positions in order", () => {
    expect(toggled(steps, [3], 1)).toEqual([1, 3]);
    expect(toggled(steps, [1, 3], 1)).toEqual([3]);
  });
  it("never ticks a step that cannot be copied", () => {
    expect(toggled(steps, [1], 2)).toEqual([1]);
  });
});

describe("whether the history strip is shown", () => {
  it("is shown until someone hides it", () => {
    expect(historyShownFrom(null)).toBe(true);
    expect(historyShownFrom("true")).toBe(true);
    expect(historyShownFrom("something else")).toBe(true);
    expect(historyShownFrom("false")).toBe(false);
  });
});
