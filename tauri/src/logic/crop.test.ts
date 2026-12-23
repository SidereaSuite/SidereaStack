import { describe, expect, it } from "vitest";
import {
  aspectOfValues, aspectRatio, centreCrossArm, dragged, drawn, effectiveTolerance, fitted, handleAt, heightOf, isFull, marginsFromValues, marginsOf,
  MINIMUM_SIZE, rectFromMargins, SQUARE, THREE_BY_FOUR, thirdsLines, TWO_BY_THREE, valuesWithRect, widthOf, type CropRect,
} from "./crop";

// Port of `CropRectangleTests` (SidereaCoreTests): the geometry of the crop rectangle.

const image = { width: 1000, height: 800 };
const rect = (minX: number, minY: number, maxX: number, maxY: number): CropRect => ({ minX, minY, maxX, maxY });

describe("margins and rectangle", () => {
  it("convert both ways", () => {
    const r = rectFromMargins({ left: 100, top: 50, right: 200, bottom: 30 }, image);
    expect(r).toEqual(rect(100, 50, 800, 770));
    expect([widthOf(r), heightOf(r)]).toEqual([700, 720]);
    expect(marginsOf(r, image)).toEqual({ left: 100, top: 50, right: 200, bottom: 30 });
  });
  it("hold margins that leave nothing apart", () => {
    expect(rectFromMargins({ left: 600, top: 0, right: 600, bottom: 0 }, image)).toEqual(rect(600, 0, 608, 800));
    expect(rectFromMargins({ left: 0, top: 500, right: 0, bottom: 500 }, image)).toEqual(rect(0, 500, 1000, 508));
  });
  it("are the whole image without margins", () => {
    expect(isFull(rectFromMargins({ left: 0, top: 0, right: 0, bottom: 0 }, image), image)).toBe(true);
    expect(isFull(rect(1, 0, 1000, 800), image)).toBe(false);
  });
  it("keep a tiny image whole", () => {
    const five = { width: 5, height: 5 };
    const whole = rectFromMargins({ left: 0, top: 0, right: 0, bottom: 0 }, five);
    expect(whole).toEqual(rect(0, 0, 5, 5));
    expect(drawn(0, 0, 5, 5, five)).toBeNull();
    expect(dragged(whole, "body", 3, -3, five)).toEqual(whole);
    expect(dragged(whole, "right", 9999, 0, five).maxX).toBe(5);
    expect(dragged(whole, "bottom", 0, 9999, five).maxY).toBe(5);
    expect(dragged(whole, "topLeft", -9999, -9999, five)).toEqual(whole);
    const one = { width: 1, height: 1 };
    const single = rectFromMargins({ left: 3, top: 3, right: 3, bottom: 3 }, one);
    expect(single).toEqual(rect(0, 0, 1, 1));
    expect(dragged(single, "bottomRight", 50, 50, one)).toEqual(single);
  });
  it("read the margins and the format from the values of the module", () => {
    const values = { left: { number: 100.4 }, top: { number: 50 }, aspect: { choice: "3:4" } };
    expect(marginsFromValues(values)).toEqual({ left: 100, top: 50, right: 0, bottom: 0 });
    expect(aspectOfValues(values)).toEqual(THREE_BY_FOUR);
    expect(aspectOfValues({ aspect: { choice: "free" } })).toBeNull();
    expect(aspectOfValues({})).toBeNull();
  });
  it("are written back into the four fields", () => {
    const written = valuesWithRect({ aspect: { choice: "free" }, top: { number: 1 } }, rect(100, 50, 800, 770), image);
    expect(written).toEqual({ aspect: { choice: "free" }, left: { number: 100 }, top: { number: 50 }, right: { number: 200 }, bottom: { number: 30 } });
  });
});

describe("guides", () => {
  it("divide the rectangle into nine equal fields", () => {
    expect(thirdsLines(rect(100, 50, 400, 350))).toEqual({ xs: [200, 300], ys: [150, 250] });
  });
  it("do not round a side that does not divide by three", () => {
    const lines = thirdsLines(rect(10, 20, 21, 30));
    expect(lines.xs[0]).toBeCloseTo(10 + 11 / 3, 9);
    expect(lines.ys[1]).toBeCloseTo(20 + 20 / 3, 9);
  });
  it("cap the arm of the centre cross at a quarter of the shorter side", () => {
    expect(centreCrossArm(rect(100, 50, 800, 770), 10)).toBe(10);
    expect(centreCrossArm(rect(0, 0, 20, 12), 10)).toBe(3);
    expect(centreCrossArm(rect(5, 7, 18, 16), 10)).toBe(2.25);
    expect(centreCrossArm(rect(0, 0, 8, 8), 10)).toBe(2);
    expect(centreCrossArm(rect(0, 0, 40, 40), 10)).toBe(10);
    expect(centreCrossArm(rect(0, 0, 40, 40), 11)).toBe(10);
  });
});

describe("dragging without a fixed shape", () => {
  const start = rect(100, 100, 500, 400);
  it("moves an edge alone", () => {
    expect(dragged(start, "left", 30, 999, image)).toEqual(rect(130, 100, 500, 400));
  });
  it("moves two edges with a corner", () => {
    expect(dragged(start, "bottomRight", 50, -20, image)).toEqual(rect(100, 100, 550, 380));
  });
  it("stops an edge at the image and short of the opposite edge", () => {
    expect(dragged(start, "left", -500, 0, image).minX).toBe(0);
    expect(dragged(start, "right", 9999, 0, image).maxX).toBe(1000);
    expect(dragged(start, "left", 9999, 0, image).minX).toBe(500 - MINIMUM_SIZE);
    expect(dragged(start, "bottom", 0, -9999, image).maxY).toBe(100 + MINIMUM_SIZE);
  });
  it("moves the body and keeps it inside the image", () => {
    expect(dragged(start, "body", 40, 10, image)).toEqual(rect(140, 110, 540, 410));
    expect(dragged(start, "body", 9999, -9999, image)).toEqual(rect(600, 0, 1000, 300));
    const whole = rect(0, 0, 1000, 800);
    expect(dragged(whole, "body", 50, -30, image)).toEqual(whole);
    expect(dragged(whole, "body", -9999, 9999, image)).toEqual(whole);
  });
  it("rounds fractions of a pixel to whole pixels", () => {
    expect(dragged(start, "left", 10.4, 0, image).minX).toBe(110);
    expect(dragged(start, "left", 10.6, 0, image).minX).toBe(111);
  });
  it("orders a drawn rectangle and keeps it inside the image", () => {
    expect(drawn(400, 300, 100, 200, image)).toEqual(rect(100, 200, 400, 300));
    expect(drawn(900, 700, 1500, 2000, image)).toEqual(rect(900, 700, 1000, 800));
    expect(drawn(10, 10, 12, 300, image)).toBeNull();
  });
});

describe("finding what is under the pointer", () => {
  const r = rect(100, 100, 500, 400);
  it("finds corners first, then edges, then the body", () => {
    expect(handleAt(r, 102, 98, 6)).toBe("topLeft");
    expect(handleAt(r, 498, 403, 6)).toBe("bottomRight");
    expect(handleAt(r, 300, 103, 6)).toBe("top");
    expect(handleAt(r, 496, 250, 6)).toBe("right");
    expect(handleAt(r, 300, 250, 6)).toBe("body");
    expect(handleAt(r, 700, 250, 6)).toBeNull();
    // An edge is only grabbed along its own length.
    expect(handleAt(r, 700, 100, 6)).toBeNull();
  });
  it("caps the reach at a third of the shorter side", () => {
    expect(effectiveTolerance(rect(100, 100, 108, 108), 6)).toBe(8 / 3);
    expect(effectiveTolerance(rect(0, 0, 300, 200), 7)).toBe(7);
    expect(effectiveTolerance(rect(0, 0, 90, 30), 20)).toBe(10);
  });
  it("leaves a rectangle smaller than the reach a body", () => {
    const small = rect(100, 100, 108, 108);
    expect(handleAt(small, 104, 104, 6)).toBe("body");
    expect(handleAt(small, 101, 101, 6)).toBe("topLeft");
    expect(handleAt(small, 107, 107, 6)).toBe("bottomRight");
    expect(handleAt(small, 104, 101, 6)).toBe("top");
  });
});

describe("a fixed shape", () => {
  it("knows its ratio in both orientations", () => {
    expect(aspectRatio(TWO_BY_THREE, false)).toBe(1.5);
    expect(aspectRatio(TWO_BY_THREE, true)).toBeCloseTo(2 / 3, 12);
    expect(aspectRatio(SQUARE, true)).toBe(1);
  });

  describe("reshaping", () => {
    it("keeps the centre and the area as far as the image allows", () => {
      // A portrait 400 x 700 becomes 2:3 portrait of about the same area: 432 x 648 around the same centre.
      expect(fitted(rect(200, 50, 600, 750), TWO_BY_THREE, image)).toEqual(rect(184, 76, 616, 724));
      // The whole 1000 x 800 image as 3:4 fills the width and leaves 25 rows each side.
      expect(fitted(rect(0, 0, 1000, 800), THREE_BY_FOUR, image)).toEqual(rect(0, 25, 1000, 775));
    });
    it("slides a rectangle near an edge in instead of cutting it", () => {
      const reshaped = fitted(rect(0, 100, 300, 400), TWO_BY_THREE, image);
      expect([reshaped.minX, widthOf(reshaped), heightOf(reshaped)]).toEqual([0, 367, 245]);
      expect([reshaped.minY, reshaped.maxY]).toEqual([128, 373]);
    });
    it("does not shrink the rectangle when the formats change back and forth", () => {
      const start = rect(200, 100, 800, 700);
      const twice = fitted(fitted(start, SQUARE, image), TWO_BY_THREE, image);
      const area = widthOf(start) * heightOf(start);
      expect(Math.abs(widthOf(twice) * heightOf(twice) - area) / area).toBeLessThan(0.01);
    });
    it("keeps both sides at the minimum for the smallest rectangle", () => {
      const smallest = rect(100, 100, 108, 108);
      expect(fitted(smallest, TWO_BY_THREE, image)).toEqual(rect(98, 100, 110, 108));
      // The odd width puts the left edge at 98.5, which rounds away from zero to 99.
      expect(fitted(smallest, THREE_BY_FOUR, image)).toEqual(rect(99, 100, 110, 108));
    });
  });

  describe("dragging a corner or an edge", () => {
    const landscape = rect(100, 100, 400, 300);
    it("keeps the ratio and the opposite corner", () => {
      const moved = dragged(landscape, "bottomRight", 90, 10, image, TWO_BY_THREE);
      expect([moved.minX, moved.minY, widthOf(moved), heightOf(moved)]).toEqual([100, 100, 390, 260]);
      // The wider of the two moves wins: 240 left of the fixed corner (400, 300).
      expect(dragged(landscape, "topLeft", 60, 0, image, SQUARE)).toEqual(rect(160, 60, 400, 300));
    });
    it("keeps the ratio around the middle of the other side for an edge", () => {
      const wider = dragged(landscape, "right", 150, 0, image, TWO_BY_THREE);
      expect([wider.minX, widthOf(wider), heightOf(wider), wider.minY, wider.maxY]).toEqual([100, 450, 300, 50, 350]);
      const taller = dragged(landscape, "bottom", 0, 100, image, SQUARE);
      expect(taller).toEqual(rect(100, 100, 400, 400));
    });
    it("stops a corner at the image", () => {
      expect(dragged(landscape, "bottomRight", 9999, 9999, image, TWO_BY_THREE)).toEqual(rect(100, 100, 1000, 700));
    });
    it("never goes below the minimum size", () => {
      const moved = dragged(landscape, "bottomRight", -9999, -9999, image, TWO_BY_THREE);
      expect(widthOf(moved)).toBeGreaterThanOrEqual(MINIMUM_SIZE);
      expect(heightOf(moved)).toBeGreaterThanOrEqual(MINIMUM_SIZE);
      expect(dragged(landscape, "right", -9999, 0, image, TWO_BY_THREE)).toEqual(rect(100, 196, 112, 204));
      expect(dragged(landscape, "bottom", 0, -9999, image, TWO_BY_THREE)).toEqual(rect(244, 100, 256, 108));
    });
    it("stops where the other side reaches the image", () => {
      expect(dragged(rect(100, 50, 400, 250), "right", 500, 0, image, TWO_BY_THREE)).toEqual(rect(100, 0, 550, 300));
      expect(dragged(rect(100, 500, 400, 700), "right", 500, 0, image, TWO_BY_THREE)).toEqual(rect(100, 400, 700, 800));
      expect(dragged(rect(30, 100, 330, 300), "bottom", 0, 400, image, TWO_BY_THREE)).toEqual(rect(0, 100, 360, 340));
    });
    it("keeps the ratio when the left and top edges are dragged", () => {
      const r = rect(300, 200, 600, 400);
      expect(dragged(r, "left", -150, 0, image, TWO_BY_THREE)).toEqual(rect(150, 150, 600, 450));
      expect(dragged(r, "top", 0, -100, image, TWO_BY_THREE)).toEqual(rect(225, 100, 675, 400));
    });
    it("keeps a standing rectangle standing", () => {
      const standing = rect(100, 100, 300, 400);
      expect(dragged(standing, "bottomRight", 50, 30, image, TWO_BY_THREE)).toEqual(rect(100, 100, 350, 475));
      expect(dragged(standing, "topLeft", 0, -90, image, TWO_BY_THREE)).toEqual(rect(40, 10, 300, 400));
    });
    it("handles 3:4 by corner and edge", () => {
      expect(dragged(landscape, "bottomRight", 100, 0, image, THREE_BY_FOUR)).toEqual(rect(100, 100, 500, 400));
      expect(dragged(landscape, "right", 100, 0, image, THREE_BY_FOUR)).toEqual(rect(100, 50, 500, 350));
      expect(dragged(landscape, "bottom", 0, 100, image, THREE_BY_FOUR)).toEqual(rect(50, 100, 450, 400));
    });
  });

  describe("drawing a new rectangle", () => {
    it("follows the direction of the drag", () => {
      expect(drawn(100, 100, 400, 150, image, SQUARE)).toEqual(rect(100, 100, 400, 400));
      expect(drawn(100, 100, 400, 150, image, TWO_BY_THREE)).toEqual(rect(100, 100, 400, 300));
      // A tall drag makes it portrait; dragging up and left grows toward the pointer.
      expect(drawn(500, 500, 450, 200, image, TWO_BY_THREE)).toEqual(rect(300, 200, 500, 500));
      expect(drawn(100, 100, 500, 200, image, THREE_BY_FOUR)).toEqual(rect(100, 100, 500, 400));
      expect(drawn(500, 500, 450, 200, image, THREE_BY_FOUR)).toEqual(rect(275, 200, 500, 500));
    });
    it("stays inside the image and refuses a rectangle that is too small", () => {
      expect(drawn(900, 700, 1500, 720, image, SQUARE)).toEqual(rect(900, 700, 1000, 800));
      expect(drawn(10, 10, 12, 12, image, SQUARE)).toBeNull();
    });
  });
});
