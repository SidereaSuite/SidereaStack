import { describe, expect, it } from "vitest";
import { chooseCorner, fit, markerBox, movedLoupe, panelBox, panelSide, positionAt } from "./loupe";

describe("fit", () => {
  it("centres the picture and keeps its proportions", () => {
    expect(fit(400, 200, 100, 100)).toEqual({ x: 100, y: 0, width: 200, height: 200 });
    expect(fit(200, 400, 100, 50)).toEqual({ x: 0, y: 150, width: 200, height: 100 });
  });
  it("shows nothing for an empty area or picture", () => {
    expect(fit(0, 200, 10, 10).width).toBe(0);
    expect(fit(200, 200, 0, 10).width).toBe(0);
  });
});

describe("panelSide", () => {
  it("is at most 320 and a multiple of 16", () => {
    expect(panelSide(2000, 2000)).toBe(320);
    expect(panelSide(500, 500)).toBe(288);
  });
  it("is none below 64", () => {
    expect(panelSide(100, 100)).toBeNull();
    expect(panelSide(110, 500)).toBe(64);
  });
});

describe("positionAt", () => {
  const shown = { x: 100, y: 50, width: 200, height: 100 };
  it("maps a point on the picture to 0...1", () => {
    expect(positionAt(200, 100, shown)).toEqual({ x: 0.5, y: 0.5 });
  });
  it("clamps a point beside the picture", () => {
    expect(positionAt(0, 500, shown)).toEqual({ x: 0, y: 1 });
  });
});

describe("markerBox", () => {
  it("scales the region of the frame onto the picture", () => {
    const marker = markerBox({ x: 100, y: 200, width: 50, height: 50 }, 1000, 500, { x: 10, y: 20, width: 500, height: 250 });
    expect(marker).toEqual({ x: 60, y: 120, width: 25, height: 25 });
  });
});

describe("chooseCorner", () => {
  const area = { w: 800, h: 600 };
  const side = 200;
  const header = 26;
  it("stays in the corner while the marker is far away", () => {
    expect(chooseCorner("bottomRight", area.w, area.h, side, header, { x: 10, y: 10, width: 20, height: 20 })).toBe("bottomRight");
  });
  it("moves away when the marker comes near the panel", () => {
    const panel = panelBox("bottomRight", area.w, area.h, side, header);
    const marker = { x: panel.x - 10, y: panel.y + 10, width: 20, height: 20 };
    expect(chooseCorner("bottomRight", area.w, area.h, side, header, marker)).not.toBe("bottomRight");
  });
  it("stays when the marker covers every corner", () => {
    expect(chooseCorner("bottomLeft", area.w, area.h, side, header, { x: 0, y: 0, width: 800, height: 600 })).toBe("bottomLeft");
  });
});

describe("movedLoupe", () => {
  const region = { x: 0, y: 0, width: 80, height: 40 };
  it("moves by a quarter of the region it magnifies", () => {
    const moved = movedLoupe({ x: 0.5, y: 0.5 }, 1, -1, region, 1000, 500);
    expect(moved.x).toBeCloseTo(0.52, 10);
    expect(moved.y).toBeCloseTo(0.48, 10);
  });
  it("moves by two pixels at least, however small the region is", () => {
    const moved = movedLoupe({ x: 0.5, y: 0.5 }, -1, 1, { x: 0, y: 0, width: 4, height: 4 }, 1000, 500);
    expect(moved.x).toBeCloseTo(0.498, 10);
    expect(moved.y).toBeCloseTo(0.504, 10);
  });
  it("stays on the frame", () => {
    expect(movedLoupe({ x: 0.999, y: 0.001 }, 1, -1, region, 1000, 500)).toEqual({ x: 1, y: 0 });
  });
});
