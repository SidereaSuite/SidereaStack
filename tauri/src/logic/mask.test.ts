import { describe, expect, it } from "vitest";
import {
  brushCursorSize, brushPayload, clampBrush, DEFAULT_BRUSH, isActive, isPainted, maskTint, NO_MASK, overlayWorksOutside, stepMaskPayload,
  usesStars,
} from "./mask";

describe("the step mask", () => {
  it("sends growth and softness for the star kinds only", () => {
    expect(stepMaskPayload({ kind: "stars", growth: 3, softness: 0.25 })).toEqual({ kind: "stars", growth: 3, softness: 0.25 });
    expect(stepMaskPayload({ kind: "outsidePainted", growth: 3, softness: 0.25 })).toEqual({ kind: "outsidePainted" });
    expect(stepMaskPayload(NO_MASK)).toEqual({ kind: "none" });
  });
  it("holds growth and softness inside their ranges", () => {
    expect(stepMaskPayload({ kind: "stars", growth: 99, softness: -1 })).toEqual({ kind: "stars", growth: 20, softness: 0 });
  });
  it("knows its kinds", () => {
    expect([usesStars("outsideStars"), usesStars("painted")]).toEqual([true, false]);
    expect([isPainted("painted"), isPainted("stars")]).toEqual([true, false]);
    expect([isActive("none"), isActive("painted")]).toEqual([false, true]);
    expect([overlayWorksOutside("outsidePainted"), overlayWorksOutside("painted")]).toEqual([true, false]);
  });
  it("tints in the colour of the --mask-tint token at half opacity", () => {
    const tint = maskTint(" #E83F3A ");
    expect(tint.opacity).toBe(0.5);
    expect([tint.red, tint.green, tint.blue].map((channel) => Math.round(channel * 255))).toEqual([0xe8, 0x3f, 0x3a]);
  });
  it("reads the short form too, and tints in no colour for a value that is none", () => {
    expect(maskTint("#f00")).toMatchObject({ red: 1, green: 0, blue: 0 });
    expect(maskTint("")).toMatchObject({ red: 0, green: 0, blue: 0 });
  });
});

describe("the brush", () => {
  it("sends the softness as the inverse of the hardness", () => {
    expect(brushPayload({ mode: "erase", size: 40, hardness: 0.8, opacity: 0.5 })).toEqual({ mode: "erase", size: 40, softness: expect.closeTo(0.2, 12), opacity: 0.5 });
    expect(brushPayload(DEFAULT_BRUSH).softness).toBe(0.5);
  });
  it("is held inside its ranges, and a number that is none becomes the least", () => {
    expect(clampBrush({ mode: "paint", size: 5000, hardness: 3, opacity: 0 })).toEqual({ mode: "paint", size: 1000, hardness: 1, opacity: 0.01 });
    expect(clampBrush({ mode: "paint", size: Number.NaN, hardness: -1, opacity: 2 })).toEqual({ mode: "paint", size: 1, hardness: 0, opacity: 1 });
  });
  it("is drawn as a circle of the size it paints at the current zoom", () => {
    // 80 image pixels at 50 % on a Retina display (pixel ratio 2): 80 * 0.5 / 2 CSS pixels.
    expect(brushCursorSize(DEFAULT_BRUSH, 0.5, 2)).toBe(20);
  });
});
