import { describe, expect, it } from "vitest";
import { clipRightInset, comparisonView } from "./comparison";

describe("comparisonView", () => {
  it("turns a view in device pixels into the magnification and the centre the divider's layout asks for", () => {
    // 2 device px per image px at a pixel ratio of 2 is 1 CSS px per image px: the image is 100 × 50 CSS px, its corner at (50, 20),
    // and the middle of the 400 × 300 area, (200, 150), lies 150 px right of that corner (1.5 widths) and 130 px below it (2.6 heights).
    const view = comparisonView({ scale: 2, x: 50, y: 20 }, { w: 400, h: 300 }, { w: 100, h: 50 }, 2);
    expect(view.magnification).toBe(1);
    expect(view.centerX).toBeCloseTo(1.5, 12);
    expect(view.centerY).toBeCloseTo(2.6, 12);
  });

  it("keeps the centre of a fitted image at half", () => {
    // 0.5 at ratio 1: 200 × 100 CSS px, corner (100, 75) in a 400 × 300 area: the middle is 100 px (0.5) and 75 px (0.75) in.
    const view = comparisonView({ scale: 0.5, x: 100, y: 75 }, { w: 400, h: 300 }, { w: 400, h: 200 }, 1);
    expect(view.magnification).toBe(0.5);
    expect(view.centerX).toBeCloseTo(0.5, 12);
    expect(view.centerY).toBeCloseTo(0.75, 12);
  });
});

describe("clipRightInset", () => {
  it("is the width right of the divider", () => {
    expect(clipRightInset(120, 400)).toBe(280);
  });

  it("stays inside the area when the divider is scrolled out of it", () => {
    expect(clipRightInset(-30, 400)).toBe(400);
    expect(clipRightInset(450, 400)).toBe(0);
  });
});
