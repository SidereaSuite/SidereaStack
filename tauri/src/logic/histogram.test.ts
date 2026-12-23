import { describe, expect, it } from "vitest";
import { channelColor, columnsPath, markerX, plotMaximum } from "./histogram";

describe("the histogram plot", () => {
  it("scales to the tallest column of any channel", () => {
    expect(plotMaximum([[1, 4], [2, 9, 3]])).toBe(9);
    expect(plotMaximum([[], [0, 0]])).toBe(1);
  });
  it("draws the columns as steps over the width, tallest at the top", () => {
    expect(columnsPath([0, 2, 1], 2, 30, 100)).toBe("M0 100 L0.00 100.00 L10.00 100.00 L10.00 0.00 L20.00 0.00 L20.00 50.00 L30.00 50.00 L30 100 Z");
    expect(columnsPath([], 1, 30, 100)).toBe("");
  });
  it("places a level on the plot and holds it at the edge when it lies outside", () => {
    expect(markerX(0.25, 200)).toBe(50);
    expect(markerX(-1, 200)).toBe(0);
    expect(markerX(3, 200)).toBe(200);
  });
  it("colours three channels red, green and blue and a mono one in the accent", () => {
    expect([0, 1, 2].map((index) => channelColor(index, 3))).toEqual(["var(--ch-r)", "var(--ch-g)", "var(--ch-b)"]);
    expect(channelColor(0, 1)).toBe("var(--accent)");
  });
});
