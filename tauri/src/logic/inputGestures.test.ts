import { describe, expect, it } from "vitest";
import { gestureFactor, nextZoomStop, wheelAction, type WheelLike } from "./inputGestures";

const wheel = (patch: Partial<WheelLike>): WheelLike => ({ deltaX: 0, deltaY: 0, deltaMode: 0, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...patch });

describe("wheelAction", () => {
  it("moves the image with two fingers on the Mac, in the direction of the fingers", () => {
    expect(wheelAction(wheel({ deltaX: 4, deltaY: 12 }), "mac")).toEqual({ kind: "pan", dx: -4, dy: -12 });
  });
  it("moves the image with the wheel of a mouse on Windows and Linux", () => {
    expect(wheelAction(wheel({ deltaY: 100 }), "windows")).toEqual({ kind: "pan", dx: 0, dy: -100 });
    expect(wheelAction(wheel({ deltaY: -3, deltaMode: 1 }), "linux")).toEqual({ kind: "pan", dx: 0, dy: 120 });
  });
  it("turns the wheel sideways with Shift on Windows and Linux", () => {
    expect(wheelAction(wheel({ deltaY: 100, shiftKey: true }), "windows")).toEqual({ kind: "pan", dx: -100, dy: 0 });
    // The Mac has made it sideways before the event arrives.
    expect(wheelAction(wheel({ deltaX: 30, shiftKey: true }), "mac")).toEqual({ kind: "pan", dx: -30, dy: 0 });
  });
  it("zooms with Command or Option and the scroll on the Mac only", () => {
    const up = wheelAction(wheel({ deltaY: -50, metaKey: true }), "mac");
    expect(up.kind).toBe("zoom");
    expect(up.kind === "zoom" && up.factor).toBeGreaterThan(1);
    expect(wheelAction(wheel({ deltaY: 50, altKey: true }), "mac")).toMatchObject({ kind: "zoom" });
    expect(wheelAction(wheel({ deltaY: -50, metaKey: true }), "windows").kind).toBe("pan");
  });
  it("zooms by 25 % a notch with Ctrl and a mouse wheel, in and out", () => {
    const zoomIn = wheelAction(wheel({ deltaY: -100, ctrlKey: true }), "windows");
    const zoomOut = wheelAction(wheel({ deltaY: 100, ctrlKey: true }), "windows");
    expect(zoomIn).toEqual({ kind: "zoom", factor: 1.25 });
    expect(zoomOut.kind === "zoom" && zoomOut.factor).toBeCloseTo(0.8, 10);
    expect(wheelAction(wheel({ deltaY: -3, deltaMode: 1, ctrlKey: true }), "linux")).toEqual({ kind: "zoom", factor: 1.25 });
  });
  it("zooms smoothly with a pinch, which arrives as small pixel deltas with Ctrl held", () => {
    const pinch = wheelAction(wheel({ deltaY: -4.5, ctrlKey: true }), "windows");
    expect(pinch.kind === "zoom" && pinch.factor).toBeCloseTo(Math.exp(0.045), 10);
    expect(pinch.kind === "zoom" && pinch.factor).toBeLessThan(1.25);
  });
});

describe("gestureFactor", () => {
  it("is the ratio of the scale to the one before, so a pinch that stands still does not zoom", () => {
    expect(gestureFactor(1, 1)).toBe(1);
    expect(gestureFactor(1, 1.5)).toBe(1.5);
    expect(gestureFactor(1.5, 1.2)).toBeCloseTo(0.8, 10);
  });
  it("ignores a scale that is no number or no size", () => {
    expect(gestureFactor(1, 0)).toBe(1);
    expect(gestureFactor(0, 2)).toBe(1);
    expect(gestureFactor(1, Number.NaN)).toBe(1);
  });
});

describe("nextZoomStop", () => {
  it("steps up the ladder of the Swift app", () => {
    expect(nextZoomStop(1, true)).toBe(2);
    expect(nextZoomStop(0.3, true)).toBe(0.5);
    expect(nextZoomStop(0.04, true)).toBe(0.05);
    expect(nextZoomStop(32, true)).toBeNull();
  });
  it("steps down", () => {
    expect(nextZoomStop(1, false)).toBe(0.5);
    expect(nextZoomStop(0.3, false)).toBe(0.25);
    expect(nextZoomStop(0.05, false)).toBeNull();
  });
  it("treats a zoom a hair off a stop as being on it", () => {
    expect(nextZoomStop(1.0004, true)).toBe(2);
    expect(nextZoomStop(0.9996, false)).toBe(0.5);
  });
});
