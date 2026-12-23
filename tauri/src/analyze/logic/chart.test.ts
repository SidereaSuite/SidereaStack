import { describe, expect, it } from "vitest";
import { afterMarquee, distanceFromWorseEdge, handleTop, limitText, markerPath, nearest, plotOf, pointsIn, shapeOf, valueAt, xOf, yOf } from "./chart";
import type { Chart, ChartPoint } from "../types";

const point = (url: string, x: number, value: number): ChartPoint => ({ url, name: url, x, value, valueText: String(value), series: 0, marked: false, kept: false, excluded: false, reference: false, spoken: "" });
const chart = (points: ChartPoint[]): Chart => ({
  metric: "stars", title: "Stars", higherIsBetter: true, axisLength: 100, yMin: 0, yMax: 100, ticks: [], points, segments: [], gaps: [], labels: [], series: ["L"],
  undated: 0, unvalued: 0, unvaluedText: null, undatedText: null, showsCameraClock: false, summary: "",
});
const plot = { left: 50, top: 10, width: 200, height: 100 };

describe("the night chart's geometry", () => {
  it("puts the best value at the top and the start of the night at the left", () => {
    const c = chart([]);
    expect(yOf(plot, c, 100)).toBe(10);
    expect(yOf(plot, c, 0)).toBe(110);
    expect(xOf(plot, c, 0)).toBe(50);
    expect(xOf(plot, c, 100)).toBe(250);
  });
  it("maps a y back to its value", () => {
    const c = chart([]);
    expect(valueAt(plot, c, yOf(plot, c, 37))).toBeCloseTo(37);
  });
  it("keeps room for the dates under the time labels", () => {
    expect(plotOf(400, 200, true).height).toBeLessThan(plotOf(400, 200, false).height);
  });
  it("selects the points inside a marquee, whatever corner it starts at", () => {
    const c = chart([point("a", 10, 90), point("b", 50, 50), point("c", 90, 10)]);
    expect(pointsIn(plot, c, { x1: 120, y1: 80, x2: 180, y2: 40 })).toEqual(["b"]);
    expect(pointsIn(plot, c, { x1: 0, y1: 0, x2: 400, y2: 400 })).toEqual(["a", "b", "c"]);
  });
  it("finds the nearest point within the radius only", () => {
    const c = chart([point("a", 50, 50)]);
    expect(nearest(plot, c, xOf(plot, c, 50) + 3, yOf(plot, c, 50) + 3)?.url).toBe("a");
    expect(nearest(plot, c, 0, 0)).toBeNull();
  });
  it("measures the drag of the limit handle from the worse edge", () => {
    expect(distanceFromWorseEdge(plot, { higherIsBetter: true }, 60)).toBe(50);
    expect(distanceFromWorseEdge(plot, { higherIsBetter: false }, 60)).toBe(50);
    expect(distanceFromWorseEdge(plot, { higherIsBetter: false }, 20)).toBe(10);
  });
  it("replaces the selection by a marquee and adds to it with a modifier", () => {
    expect([...afterMarquee(new Set(["x"]), ["a"], false)]).toEqual(["a"]);
    expect([...afterMarquee(new Set(["x"]), ["a"], true)]).toEqual(["x", "a"]);
  });
  it("gives every series its own shape, so colour is never the only difference", () => {
    expect(new Set([0, 1, 2, 3, 4].map(shapeOf)).size).toBe(5);
    expect(shapeOf(5)).toBe(shapeOf(0));
    expect(markerPath("square", 0, 0, 3)).toContain("Z");
  });
});

describe("the limit handle and the marks", () => {
  it("rests inside the plot on the better side of the worse edge when no limit is set", () => {
    // Stars: more is better, so the worse edge is the bottom and the handle sits just above it.
    expect(handleTop(plot, true, null)).toBe(plot.top + plot.height - 16);
    // FWHM: less is better, the worse edge is the top and the handle hangs below it.
    expect(handleTop(plot, false, null)).toBe(plot.top);
  });
  it("sits on the better side of a set line and stays inside the plot", () => {
    expect(handleTop(plot, true, 60)).toBe(44);
    expect(handleTop(plot, false, 60)).toBe(60);
    expect(handleTop(plot, false, 500)).toBe(plot.top + plot.height - 16);
    expect(handleTop(plot, true, 0)).toBe(plot.top);
  });
  it("reads the signal as a percent and the rest with up to three decimals", () => {
    expect(limitText("signal", 0.456)).toBe("46 %");
    expect(limitText("fwhm", 2.34567, "en")).toBe("2.346");
    expect(limitText("stars", 120, "en")).toBe("120");
  });
  it("draws a marked frame as a diamond and a group's square a little inside its box", () => {
    const diamond = markerPath("diamond", 10, 10, 4);
    expect(diamond.startsWith("M 10 ")).toBe(true);
    expect(diamond).toContain("L 14.5");
    expect(markerPath("square", 0, 0, 5)).toContain("-4.2");
  });
});
