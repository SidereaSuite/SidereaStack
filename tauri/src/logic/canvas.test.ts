import { describe, expect, it } from "vitest";
import {
  EMPTY_CANVAS, activeLayout, desktopOf, hasWindows, minimizedWindows, resizedFrame, viewFromState, viewStateOf, visibleWindows, windowTitle,
  type CanvasDto, type CanvasWindowDto, type LayoutDto,
} from "./canvas";

const frame = { x: 100, y: 80, width: 400, height: 300 };
const minimum = { w: 200, h: 120 };
const window = (id: string, extra: Partial<CanvasWindowDto> = {}): CanvasWindowDto => ({
  id,
  frame,
  state: "normal",
  isMinimized: false,
  display: frame,
  ...extra,
});

describe("resizedFrame", () => {
  it("moves the east and south edges and keeps the corner", () => {
    expect(resizedFrame(frame, "e", 50, 99, minimum)).toEqual({ x: 100, y: 80, width: 450, height: 300 });
    expect(resizedFrame(frame, "s", 99, 40, minimum)).toEqual({ x: 100, y: 80, width: 400, height: 340 });
    expect(resizedFrame(frame, "se", 10, 20, minimum)).toEqual({ x: 100, y: 80, width: 410, height: 320 });
  });

  it("moves the corner with the west and north edges and keeps the opposite edge in place", () => {
    expect(resizedFrame(frame, "w", -30, 0, minimum)).toEqual({ x: 70, y: 80, width: 430, height: 300 });
    expect(resizedFrame(frame, "n", 0, -30, minimum)).toEqual({ x: 100, y: 50, width: 400, height: 330 });
    expect(resizedFrame(frame, "nw", 20, 10, minimum)).toEqual({ x: 120, y: 90, width: 380, height: 290 });
  });

  it("never goes below the minimum and does not push the window along", () => {
    const small = resizedFrame(frame, "w", 900, 0, minimum);
    expect(small.width).toBe(200);
    expect(small.x + small.width).toBe(500);
    const flat = resizedFrame(frame, "n", 0, 900, minimum);
    expect(flat.height).toBe(120);
    expect(flat.y + flat.height).toBe(380);
    expect(resizedFrame(frame, "se", -900, -900, minimum)).toMatchObject({ width: 200, height: 120 });
  });

  it("does not change the other axis of a straight edge", () => {
    expect(resizedFrame(frame, "n", 500, -10, minimum).width).toBe(400);
    expect(resizedFrame(frame, "e", 10, 500, minimum).height).toBe(300);
  });
});

describe("the arrangement", () => {
  const layouts: LayoutDto[] = [
    { windows: [window("A"), window("B", { isMinimized: true })], activeId: "A" },
    { windows: [], activeId: null },
    { windows: [window("C")], activeId: "C" },
  ];
  const canvas: CanvasDto = { ...EMPTY_CANVAS, desktops: layouts, activeIndex: 2 };

  it("reads the shown desktop", () => {
    expect(activeLayout(canvas).activeId).toBe("C");
    expect(activeLayout({ ...canvas, activeIndex: 9 }).windows).toEqual([]);
  });

  it("separates the windows on the surface from the minimized ones", () => {
    expect(visibleWindows(layouts[0]!).map((w) => w.id)).toEqual(["A"]);
    expect(minimizedWindows(layouts[0]!).map((w) => w.id)).toEqual(["B"]);
  });

  it("finds the desktop of a window and which desktops hold windows", () => {
    expect(desktopOf(canvas, "C")).toBe(2);
    expect(desktopOf(canvas, "B")).toBe(0);
    expect(desktopOf(canvas, "Z")).toBe(-1);
    expect(layouts.map(hasWindows)).toEqual([true, false, true]);
  });
});

describe("windowTitle", () => {
  it("names the file, the Fit view and the zoom", () => {
    expect(windowTitle("M31.fits", true, "37 %")).toBe("M31.fits · Fit · 37 %");
    expect(windowTitle("M31.fits", false, "100 %")).toBe("M31.fits · 100 %");
  });
});

describe("the view as the session file keeps it", () => {
  const image = { w: 4000, h: 2000 };
  const box = { w: 800, h: 600 };

  it("takes the image point in the middle of the area as the center", () => {
    // At 50 % on a plain display the image is 2000 x 1000 CSS pixels; its middle is in the middle of the area.
    const view = { scale: 0.5, x: (800 - 2000) / 2, y: (600 - 1000) / 2 };
    const saved = viewStateOf(view, box, image, 1, false);
    expect(saved.centerX).toBeCloseTo(0.5);
    expect(saved.centerY).toBeCloseTo(0.5);
    expect(saved.magnification).toBe(0.5);
    expect(saved.isFit).toBe(false);
  });

  it("restores the same view in an area of another size around the same point", () => {
    const view = { scale: 2, x: -300, y: -120 };
    const saved = viewStateOf(view, box, image, 2, false);
    expect(viewFromState(saved, box, image, 2)).toEqual({ scale: 2, x: expect.closeTo(-300), y: expect.closeTo(-120) });
    // A bigger area shows the same point in its middle.
    const bigger = viewFromState(saved, { w: 1600, h: 1000 }, image, 2);
    const again = viewStateOf(bigger, { w: 1600, h: 1000 }, image, 2, false);
    expect(again.centerX).toBeCloseTo(saved.centerX);
    expect(again.centerY).toBeCloseTo(saved.centerY);
  });
});
