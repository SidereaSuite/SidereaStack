import { describe, expect, it } from "vitest";
import {
  axisDecimals, axisTicks, clippedSummary, columnsArea, columnsLine, curveLine, initialViewport, isInitialViewport, levelAtX, levelX, MAX_X_ZOOM, MAX_Y_ZOOM,
  pan, pickHandle, plotPeak, rangeOf, spanOf, zoomRatio, zoomX, zoomY,
} from "./stretchPlot";
import type { StretchHandle } from "./stretchControls";

// The viewport part ports `StretchViewportTests` (SidereaCoreTests).

describe("the viewport", () => {
  it("starts showing everything", () => {
    const viewport = initialViewport();
    expect(rangeOf(viewport)).toEqual([0, 1]);
    expect(isInitialViewport(viewport)).toBe(true);
  });

  it("keeps the point under the pointer where it is when zooming", () => {
    const zoomed = zoomX(initialViewport(), 4, 0.25);
    expect(zoomed.xZoom).toBe(4);
    // The point at 25 % of the old width (0.25) stays at 25 % of the new width.
    expect(zoomed.start + 0.25 * spanOf(zoomed)).toBeCloseTo(0.25, 12);
    const [from, to] = rangeOf(zoomed);
    expect(from).toBeGreaterThanOrEqual(0);
    expect(to).toBeLessThanOrEqual(1);
  });

  it("zooms between one and the maximum", () => {
    expect(zoomX(initialViewport(), 0.1, 0.5).xZoom).toBe(1);
    expect(zoomX(initialViewport(), 1_000_000, 0.5).xZoom).toBe(MAX_X_ZOOM);
    expect(MAX_X_ZOOM).toBe(128);
    expect(zoomY(initialViewport(), 1_000_000).yZoom).toBe(MAX_Y_ZOOM);
    expect(zoomY(zoomY(initialViewport(), 1_000_000), 1e-9).yZoom).toBe(1);
  });

  it("stays inside 0...1 when zooming out at the right edge", () => {
    const zoomed = zoomX(initialViewport(), 8, 1);
    expect(rangeOf(zoomed)[1]).toBeCloseTo(1, 12);
    const out = zoomX(zoomed, 0.5, 1);
    expect(rangeOf(out)[1]).toBeLessThanOrEqual(1 + 1e-12);
    expect(out.xZoom).toBe(4);
  });

  it("pans with the drag and stops at the ends", () => {
    const zoomed = zoomX(initialViewport(), 4, 0);
    // A drag of half the visible width to the right moves the content with it, so the range moves left (clamped at 0).
    expect(pan(zoomed, 0.5).start).toBe(0);
    expect(pan(pan(zoomed, 0.5), -0.5).start).toBeCloseTo(0.125, 12);
    expect(rangeOf(pan(zoomed, -100))[1]).toBeCloseTo(1, 12);
  });

  it("is the initial one again after a reset", () => {
    expect(isInitialViewport(zoomY(zoomX(initialViewport(), 8, 0.7), 3))).toBe(false);
  });
});

describe("levels on a plot", () => {
  const range: [number, number] = [0.2, 0.4];
  it("places a level over the visible range, at the edge when it lies outside", () => {
    expect(levelX(0.3, range, 400)).toBeCloseTo(200, 9);
    expect(levelX(0.1, range, 400)).toBe(0);
    expect(levelX(0.9, range, 400)).toBe(400);
  });
  it("turns an x position back into a level and clamps it to the plot", () => {
    expect(levelAtX(100, range, 400)).toBeCloseTo(0.25, 12);
    expect(levelAtX(-10, range, 400)).toBe(0.2);
    expect(levelAtX(900, range, 400)).toBe(0.4);
    expect(levelAtX(5, range, 0)).toBe(0.2);
  });
});

describe("picking a triangle", () => {
  const handle = (id: string, level: number): StretchHandle => ({ id, marker: "shadows", label: id, level });
  const range: [number, number] = [0, 1];
  it("takes the nearest triangle within reach and remembers the offset to its centre", () => {
    const picked = pickHandle([handle("a", 0.25), handle("b", 0.5)], range, 108, 400, 12);
    expect(picked?.id).toBe("a");
    expect(picked?.offset).toBeCloseTo(100 - 108, 9);
  });
  it("takes nothing out of reach", () => {
    expect(pickHandle([handle("a", 0.25)], range, 200, 400, 12)).toBeNull();
  });
  it("prefers the later one of two on the same spot", () => {
    expect(pickHandle([handle("a", 0.5), handle("b", 0.5)], range, 200, 400, 12)?.id).toBe("b");
  });
  it("cannot pick a marker outside the visible range", () => {
    expect(pickHandle([handle("a", 0.9)], [0, 0.5], 400, 400, 12)).toBeNull();
  });
});

describe("the axis", () => {
  it("shows as many decimals as the zoom needs", () => {
    expect(axisDecimals([0, 1])).toBe(2);
    expect(axisDecimals([0.2, 0.4])).toBe(3);
    expect(axisDecimals([0.2, 0.22])).toBe(4);
    expect(axisDecimals([0.2, 0.202])).toBe(5);
  });
  it("has five ticks over the range", () => {
    expect(axisTicks([0, 1]).map((tick) => tick.text)).toEqual(["0.00", "0.25", "0.50", "0.75", "1.00"]);
    expect(axisTicks([0.2, 0.4]).map((tick) => tick.fraction)).toEqual([0, 0.25, 0.5, 0.75, 1]);
  });
  it("writes the zoom as a ratio", () => {
    expect(zoomRatio(4)).toBe("4:1");
    expect(zoomRatio(1.5)).toBe("1.5:1");
  });
});

describe("paths", () => {
  it("scales the columns against the tallest one and cuts what the y zoom pushes out of the plot", () => {
    const channels = [[1, 2, 4], [0, 0, 2]];
    expect(plotPeak(channels)).toBe(4);
    expect(columnsLine([1, 2, 4], 4, 1, 3, 100)).toBe("M0.50 75.00 L1.50 50.00 L2.50 0.00");
    expect(columnsLine([1, 2, 4], 4, 2, 3, 100)).toBe("M0.50 50.00 L1.50 0.00 L2.50 0.00");
    expect(columnsLine([1], 0, 1, 3, 100)).toBe("");
    expect(columnsArea([1, 2, 4], 4, 1, 3, 100)).toBe("M0.50 75.00 L1.50 50.00 L2.50 0.00 L3 100 L0 100 Z");
  });
  it("draws the curve over the whole width with its outputs held to 0...1", () => {
    expect(curveLine([0, 0.5, 1.5], 100, 10)).toBe("M0.00 10.00 L50.00 5.00 L100.00 0.00");
    expect(curveLine([0.5], 100, 10)).toBe("");
  });
});

describe("the clipped readout", () => {
  const counts = [
    { below: 10, above: 1, total: 1000 },
    { below: 20, above: 2, total: 1000 },
    { below: 30, above: 3, total: 1000 },
  ];
  it("adds the three channels of RGB/K, the percent being of one channel", () => {
    expect(clippedSummary(counts, "shadows", null)).toEqual({ clipped: 60, fraction: 0.06, combined: true });
    expect(clippedSummary(counts, "highlights", null)).toEqual({ clipped: 6, fraction: 0.006, combined: true });
  });
  it("reads one channel when a channel is shown", () => {
    expect(clippedSummary(counts, "shadows", 1)).toEqual({ clipped: 20, fraction: 0.02, combined: false });
    expect(clippedSummary(counts, "shadows", 5)).toBeNull();
  });
  it("says nothing before there is a measurement", () => {
    expect(clippedSummary([], "shadows", null)).toBeNull();
  });
});
