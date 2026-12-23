import { describe, expect, it } from "vitest";
import { clampToImage, crosshairKey, crosshairPath, crosshairReadoutText, crosshairSpokenText, movedCrosshair, viewKeepingVisible, visibleCenterPixel } from "./crosshair";
import { imageToScreen, type Size, type View } from "./viewport";

const image: Size = { w: 100, h: 50 };
const box: Size = { w: 400, h: 300 };
const key = (over: Partial<Parameters<typeof crosshairKey>[0]>) =>
  crosshairKey({ key: "ArrowRight", altKey: true, shiftKey: false, metaKey: false, ctrlKey: false, ...over });

describe("crosshairKey", () => {
  it("moves by one pixel with Alt and an arrow key", () => {
    expect(key({ key: "ArrowLeft" })).toEqual({ dx: -1, dy: 0 });
    expect(key({ key: "ArrowRight" })).toEqual({ dx: 1, dy: 0 });
    expect(key({ key: "ArrowUp" })).toEqual({ dx: 0, dy: -1 });
    expect(key({ key: "ArrowDown" })).toEqual({ dx: 0, dy: 1 });
  });

  it("jumps by ten pixels with Shift", () => {
    expect(key({ key: "ArrowLeft", shiftKey: true })).toEqual({ dx: -10, dy: 0 });
    expect(key({ key: "ArrowDown", shiftKey: true })).toEqual({ dx: 0, dy: 10 });
  });

  it("ignores an arrow key without Alt, and Alt with Command or Control (those switch image windows)", () => {
    expect(key({ altKey: false })).toBeNull();
    expect(key({ metaKey: true })).toBeNull();
    expect(key({ ctrlKey: true })).toBeNull();
    expect(key({ key: "a" })).toBeNull();
  });
});

describe("clampToImage", () => {
  it("keeps a pixel on the image", () => {
    expect(clampToImage({ x: -3, y: 70 }, image)).toEqual({ x: 0, y: 49 });
    expect(clampToImage({ x: 100, y: -1 }, image)).toEqual({ x: 99, y: 0 });
    expect(clampToImage({ x: 5, y: 6 }, image)).toEqual({ x: 5, y: 6 });
  });
});

describe("visibleCenterPixel", () => {
  it("is the image pixel in the middle of the area", () => {
    // Scale 4 device pixels per image pixel at dpr 2: two CSS pixels per image pixel, the image starts at (100, 100).
    const view: View = { scale: 4, x: 100, y: 100 };
    expect(visibleCenterPixel(view, box, image, 2)).toEqual({ x: 50, y: 25 });
  });

  it("stays on the image when the middle of the area lies outside it", () => {
    const view: View = { scale: 1, x: 300, y: 0 };
    expect(visibleCenterPixel(view, box, image, 1)).toEqual({ x: 0, y: 49 });
  });
});

describe("movedCrosshair", () => {
  const start = { x: 20, y: 10 };
  it("starts from the middle of the view when there is no crosshair yet", () => {
    expect(movedCrosshair(null, 1, 0, start, image)).toEqual({ x: 21, y: 10 });
  });

  it("moves the crosshair that is there", () => {
    expect(movedCrosshair({ x: 5, y: 5 }, 0, 10, start, image)).toEqual({ x: 5, y: 15 });
  });

  it("stops at the edges of the image", () => {
    expect(movedCrosshair({ x: 2, y: 3 }, -10, -10, start, image)).toEqual({ x: 0, y: 0 });
    expect(movedCrosshair({ x: 95, y: 45 }, 10, 10, start, image)).toEqual({ x: 99, y: 49 });
  });
});

describe("viewKeepingVisible", () => {
  const view: View = { scale: 1, x: 0, y: 0 };
  const large: Size = { w: 1000, h: 1000 };

  it("leaves the view alone while the pixel is well inside the area", () => {
    expect(viewKeepingVisible(view, box, large, 1, { x: 200, y: 150 })).toBe(view);
  });

  it("brings a pixel that left the area back, centred", () => {
    const zoomed: View = { scale: 8, x: 0, y: 0 };
    const shifted = viewKeepingVisible(zoomed, box, large, 1, { x: 100, y: 100 });
    const at = imageToScreen(shifted, 100.5, 100.5, 1);
    expect(at.x).toBeCloseTo(box.w / 2, 6);
    expect(at.y).toBeCloseTo(box.h / 2, 6);
  });

  it("brings a pixel that is too close to the edge back as well", () => {
    // The margin is 10 % of the shorter side (30 CSS pixels): a pixel at x = 395 is inside the area but not clear of the edge.
    const zoomed: View = { scale: 1, x: 0, y: 0 };
    const shifted = viewKeepingVisible(zoomed, box, large, 1, { x: 395, y: 100 });
    expect(shifted).not.toBe(zoomed);
    expect(imageToScreen(shifted, 395.5, 100.5, 1).x).toBeCloseTo(box.w / 2, 6);
  });
});

describe("crosshairPath", () => {
  it("draws two lines through the middle of the pixel with a gap around it, across the whole area", () => {
    // Two CSS pixels per image pixel (scale 2 at dpr 1), the image at (10, 20): pixel (5, 3) has its middle at (10 + 11, 20 + 7) = (21, 27).
    const view: View = { scale: 2, x: 10, y: 20 };
    const gap = 6; // the smallest gap: a pixel of two CSS pixels needs no more
    expect(crosshairPath(view, box, 1, { x: 5, y: 3 })).toBe(`M0 27H${21 - gap}M${21 + gap} 27H400M21 0V${27 - gap}M21 ${27 + gap}V300`);
  });

  it("leaves the whole pixel visible when it is large", () => {
    // Scale 40: a pixel is 40 CSS pixels wide, its middle is at 100, and the gap is half the pixel plus three, 23.
    const view: View = { scale: 40, x: 0, y: 0 };
    expect(crosshairPath(view, box, 1, { x: 2, y: 2 })).toBe("M0 100H77M123 100H400M100 0V77M100 123V300");
  });
});

describe("the readout texts", () => {
  const readout = { x: 12, y: 34, channels: [{ label: "R", value: "0.100" }, { label: "G", value: "0.200" }] };

  it("show the position and the values of the channels in the status bar", () => {
    expect(crosshairReadoutText(readout)).toBe("12 / 34   R 0.100  G 0.200");
  });

  it("say them as a sentence for a screen reader", () => {
    expect(crosshairSpokenText(readout)).toBe("Pixel 12, 34: R 0.100, G 0.200");
  });
});
