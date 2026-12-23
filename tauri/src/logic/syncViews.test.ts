import { describe, expect, it } from "vitest";
import { canSyncViews, syncFollowers } from "./syncViews";

const view = { isFit: false, magnification: 2, centerX: 0.25, centerY: 0.75 };

describe("canSyncViews", () => {
  it("needs two windows on the desktop", () => {
    expect(canSyncViews(0)).toBe(false);
    expect(canSyncViews(1)).toBe(false);
    expect(canSyncViews(2)).toBe(true);
    expect(canSyncViews(5)).toBe(true);
  });
});

describe("syncFollowers", () => {
  it("gives every other window the view of the active one", () => {
    expect(syncFollowers(["a", "b", "c"], "b", view)).toEqual([{ id: "a", ...view }, { id: "c", ...view }]);
  });
  it("gives Fit as Fit", () => {
    expect(syncFollowers(["a", "b"], "a", { ...view, isFit: true })).toEqual([{ id: "b", ...view, isFit: true }]);
  });
  it("has nobody to follow with one window", () => {
    expect(syncFollowers(["a"], "a", view)).toEqual([]);
  });
});
