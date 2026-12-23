import { describe, expect, it } from "vitest";
import { borderOf, cellKey, isMarked, rowHeight, scrolls, toggleMark } from "./matrix";

describe("rowHeight", () => {
  it("has a minimum", () => {
    expect(rowHeight(1)).toBe(72);
  });

  it("grows with the lights a session lists", () => {
    expect(rowHeight(6)).toBe(6 * 16 + 16);
  });
});

describe("scrolls", () => {
  it("scrolls from six columns on", () => {
    expect(scrolls(5, 3000)).toBe(false);
    expect(scrolls(6, 3000)).toBe(true);
  });

  it("scrolls when the cells would get narrower than their minimum", () => {
    expect(scrolls(3, 560)).toBe(true);
    expect(scrolls(3, 1080)).toBe(false);
  });

  it("does not scroll before the width is known", () => {
    expect(scrolls(3, 0)).toBe(false);
  });
});

describe("borderOf", () => {
  it("draws an own and a missing cell strong, a missing one dashed", () => {
    expect(borderOf("own")).toEqual({ width: 2, dash: "" });
    expect(borderOf("missing")).toEqual({ width: 2, dash: "4 3" });
    expect(borderOf("withoutFlat")).toEqual({ width: 1, dash: "1.5 3" });
    expect(borderOf("shared")).toEqual({ width: 1, dash: "" });
  });
});

describe("marking cells", () => {
  const cells: [string, string][] = [["n1", "flat:l"], ["n2", "dark:180"]];

  it("marks the cells of a check and takes the mark away on a second click", () => {
    const marked = toggleMark(new Set(), cells);
    expect(marked).toEqual(new Set([cellKey("n1", "flat:l"), cellKey("n2", "dark:180")]));
    expect(isMarked(marked, cells)).toBe(true);
    expect(toggleMark(marked, cells).size).toBe(0);
  });

  it("another check replaces the mark", () => {
    const marked = toggleMark(new Set(), cells);
    expect(toggleMark(marked, [["n3", "bias"]])).toEqual(new Set([cellKey("n3", "bias")]));
  });

  it("a check without cells marks nothing", () => {
    expect(isMarked(new Set(), [])).toBe(false);
  });
});
