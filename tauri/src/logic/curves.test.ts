import { describe, expect, it } from "vitest";
import {
  applyingPreset, curvePath, identityCurve, insertingPointAtInput, isIdentity, movingPoint, pointIndexNear, removingPoint, sCurve,
  steppingPoint, valueAt, withPivot,
} from "./curves";

describe("valueAt", () => {
  it("is the straight line for the identity curve", () => {
    for (const x of [0, 0.2, 0.5, 0.99, 1]) expect(valueAt(identityCurve(), x)).toBeCloseTo(x, 12);
    expect(isIdentity(identityCurve())).toBe(true);
  });
  it("passes through its points and never leaves 0...1 (monotone, no overshoot)", () => {
    const curve = sCurve(0.25, 0.3);
    for (const point of curve.points) expect(valueAt(curve, point.x)).toBeCloseTo(point.y, 12);
    let previous = -1;
    for (let step = 0; step <= 200; step++) {
      const value = valueAt(curve, step / 200);
      expect(value).toBeGreaterThanOrEqual(previous);
      expect(value).toBeGreaterThanOrEqual(0);
      expect(value).toBeLessThanOrEqual(1);
      previous = value;
    }
  });
  it("keeps the output of the first and last point outside their inputs", () => {
    const curve = { points: [{ x: 0.2, y: 0.1 }, { x: 0.8, y: 0.9 }] };
    expect(valueAt(curve, 0)).toBe(0.1);
    expect(valueAt(curve, 1)).toBe(0.9);
  });
  it("is the cubic Hermite of the Fritsch and Carlson tangents", () => {
    // Slopes 0.8 and 1.2 give the tangent 1.0 at the middle point: at t = 0.5 of the first segment the value is
    // 0.5 * 0.4 + 0.125 * 0.5 * (0.8 - 1.0) = 0.1875.
    const curve = { points: [{ x: 0, y: 0 }, { x: 0.5, y: 0.4 }, { x: 1, y: 1 }] };
    expect(valueAt(curve, 0.25)).toBeCloseTo(0.1875, 12);
  });
});

describe("editing", () => {
  const curve = sCurve(0.25, 0.15);
  it("finds the point nearest within the radius", () => {
    expect(pointIndexNear(curve, 0.26, 0.26, 0.05)).toBe(2);
    expect(pointIndexNear(curve, 0.5, 0.1, 0.05)).toBe(-1);
  });
  it("inserts a point on the curve and keeps the inputs ascending", () => {
    const inserted = insertingPointAtInput(identityCurve(), 0.5)!;
    expect(inserted.index).toBe(1);
    expect(inserted.curve.points[1]).toEqual({ x: 0.5, y: 0.5 });
    expect(insertingPointAtInput(identityCurve(), 0.0004)).toBeNull();
  });
  it("takes no more than 16 points and keeps two", () => {
    let full = identityCurve();
    for (let index = 1; index <= 14; index++) full = insertingPointAtInput(full, index / 16)!.curve;
    expect(full.points).toHaveLength(16);
    expect(insertingPointAtInput(full, 0.03)).toBeNull();
    expect(removingPoint(identityCurve(), 0)).toBeNull();
    expect(removingPoint(curve, 2)!.points).toHaveLength(4);
  });
  it("holds a moved point between its neighbours and inside 0...1", () => {
    const moved = movingPoint(curve, 2, 5, -3)!;
    expect(moved.points[2]!.x).toBeCloseTo(curve.points[3]!.x - 0.001, 12);
    expect(moved.points[2]!.y).toBe(0);
    expect(movingPoint(curve, 9, 0.5, 0.5)).toBeNull();
  });
  it("nudges a point for the arrow keys", () => {
    expect(steppingPoint(identityCurve(), 1, -0.1, 0)!.points[1]).toEqual({ x: 0.9, y: 1 });
  });
});

describe("presets", () => {
  it("rebuild every curve around the pivot with the strength of the preset", () => {
    const set = applyingPreset(withPivot(applyingPreset({ master: identityCurve(), red: identityCurve(), green: identityCurve(), blue: identityCurve(), pivot: 0.25 }, "light"), 0.4), "strong");
    expect(set.pivot).toBe(0.4);
    expect(set.master.points[1]!.y).toBeCloseTo(0.2 * 0.5, 12);
  });
  it("draws the curve as a path from left to right", () => {
    const path = curvePath(identityCurve(), 100, 100, 4);
    expect(path).toBe("M0.00 100.00 L25.00 75.00 L50.00 50.00 L75.00 25.00 L100.00 0.00");
  });
});
