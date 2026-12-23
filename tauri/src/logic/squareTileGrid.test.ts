import { describe, expect, it } from "vitest";
import { focusTarget, gridWidth, MODULE_GRID, tileSize } from "./squareTileGrid";

describe("the square tile grid", () => {
  it("makes a tile as wide as the width allows for three columns, at most 96", () => {
    // 320 px panel with 12 px padding: 296 wide, two gaps of 6.
    expect(tileSize(MODULE_GRID, 296)).toBeCloseTo((296 - 12) / 3);
    expect(tileSize(MODULE_GRID, 1000)).toBe(96);
    expect(tileSize(MODULE_GRID, 5)).toBe(0);
  });
  it("is exactly as wide as its tiles and gaps", () => {
    expect(gridWidth(MODULE_GRID, 90)).toBe(3 * 90 + 12);
  });
  it("moves the focus by an arrow key and stays at the edges", () => {
    expect(focusTarget(4, 1, 7)).toBe(5);
    expect(focusTarget(4, -3, 7)).toBe(1);
    expect(focusTarget(6, 1, 7)).toBe(6);
    expect(focusTarget(1, -3, 7)).toBe(1);
  });
});
