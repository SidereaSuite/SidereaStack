import { describe, expect, it } from "vitest";
import { missingPages, scrollToReveal, visibleWindow } from "./virtual";

describe("visibleWindow", () => {
  it("draws the rows in view and the overscan around them", () => {
    const window = visibleWindow(5000, 28, 2800, 560, 8);
    expect(window).toEqual({ start: 92, end: 128, before: 92 * 28, after: (5000 - 128) * 28 });
  });

  it("draws a row that is half scrolled out at the top", () => {
    // 2810 px is 10 px into row 100: row 100 is still partly in view.
    const window = visibleWindow(5000, 28, 2810, 560, 0);
    expect(window.start).toBe(100);
  });

  it("keeps the scroll height of the whole table", () => {
    const window = visibleWindow(5000, 28, 70000, 560, 8);
    expect(window.before + (window.end - window.start) * 28 + window.after).toBe(5000 * 28);
  });

  it("starts at the top", () => {
    const window = visibleWindow(100, 28, 0, 280, 4);
    expect(window.start).toBe(0);
    expect(window.end).toBe(14);
  });

  it("ends at the last row", () => {
    expect(visibleWindow(10, 28, 10_000, 280, 4).end).toBe(10);
  });

  it("draws nothing for an empty table", () => {
    expect(visibleWindow(0, 28, 0, 280)).toEqual({ start: 0, end: 0, before: 0, after: 0 });
  });

  it("never draws more than a view and its overscan, however many rows there are", () => {
    const window = visibleWindow(1_000_000, 28, 14_000_000, 560, 8);
    expect(window.end - window.start).toBeLessThanOrEqual(20 + 16 + 1);
  });
});

describe("scrollToReveal", () => {
  it("keeps the position when the row is in view", () => {
    expect(scrollToReveal(5, 28, 100, 280)).toBe(100);
  });

  it("scrolls up to a row above the view", () => {
    expect(scrollToReveal(1, 28, 100, 280)).toBe(28);
  });

  it("scrolls down to a row below the view", () => {
    expect(scrollToReveal(30, 28, 0, 280)).toBe(30 * 28 + 28 - 280);
  });
});

describe("missingPages", () => {
  it("lists the pages of the window that are not held", () => {
    expect(missingPages(90, 210, 100, (page) => page === 1)).toEqual([0, 2]);
  });

  it("lists nothing for an empty window", () => {
    expect(missingPages(5, 5, 100, () => false)).toEqual([]);
  });

  it("lists nothing when all are held", () => {
    expect(missingPages(0, 250, 100, () => true)).toEqual([]);
  });
});
