// The crop rectangle on the image (SIDEREA-272; Swift: `CropRectangle` and `CropAspect` in SidereaCore, `Workspace` for the margins). It is the
// pointer's view of the four margins of the Crop module, and all the geometry of dragging (a new rectangle, an edge, a corner, the whole
// rectangle) lives here, so the overlay only turns pointer positions into image pixels. Nothing here is ever outside the image or smaller
// than `MINIMUM_SIZE`. Whole image pixels, top-left origin: `minX`/`minY` are the first kept column and row, `maxX`/`maxY` the first one past.

import type { ParameterValues } from "./parameters";

/** The id of the Crop module (Rust: `CropModule::ID`). */
export const CROP_MODULE_ID = "builtin.crop";

/** The smallest side a rectangle can be dragged down to. */
export const MINIMUM_SIZE = 8;

/** A fixed shape: `long` : `short`, such as 3 : 2. Whether it lies or stands is not part of it; the rectangle keeps its orientation. */
export interface CropAspect {
  long: number;
  short: number;
}
export const SQUARE: CropAspect = { long: 1, short: 1 };
export const TWO_BY_THREE: CropAspect = { long: 3, short: 2 };
export const THREE_BY_FOUR: CropAspect = { long: 4, short: 3 };

/** Width over height of a rectangle of this shape lying down (`portrait` false) or standing up. */
export function aspectRatio(aspect: CropAspect, portrait: boolean): number {
  const landscape = aspect.long / aspect.short;
  return portrait ? 1 / landscape : landscape;
}

export const sameAspect = (a: CropAspect | null, b: CropAspect | null): boolean => (a === null || b === null ? a === b : a.long === b.long && a.short === b.short);

export interface CropRect {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export const sameRect = (a: CropRect | null, b: CropRect | null): boolean =>
  a === null || b === null ? a === b : a.minX === b.minX && a.minY === b.minY && a.maxX === b.maxX && a.maxY === b.maxY;

/** The parts of a rectangle a pointer can take hold of. */
export type CropHandle = "topLeft" | "top" | "topRight" | "right" | "bottomRight" | "bottom" | "bottomLeft" | "left" | "body";

export interface ImageSize {
  width: number;
  height: number;
}

/** Rounds like Swift's `rounded()`: halves away from zero (`Math.round` rounds them up). */
const round = (value: number): number => Math.sign(value) * Math.round(Math.abs(value));
const clamp = (value: number, low: number, high: number): number => Math.min(Math.max(value, low), Math.max(high, low));

export const widthOf = (rect: CropRect): number => rect.maxX - rect.minX;
export const heightOf = (rect: CropRect): number => rect.maxY - rect.minY;

/** The rectangle the four margins leave; margins that would leave less than `MINIMUM_SIZE` are held apart, so the result is always valid. */
export function rectFromMargins(margins: Margins, image: ImageSize): CropRect {
  const minX = clamp(margins.left, 0, Math.max(image.width - MINIMUM_SIZE, 0));
  const minY = clamp(margins.top, 0, Math.max(image.height - MINIMUM_SIZE, 0));
  return {
    minX,
    minY,
    maxX: clamp(image.width - margins.right, Math.min(minX + MINIMUM_SIZE, image.width), image.width),
    maxY: clamp(image.height - margins.bottom, Math.min(minY + MINIMUM_SIZE, image.height), image.height),
  };
}

export interface Margins {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** The margins that cut exactly this rectangle out of an image of the given size. */
export const marginsOf = (rect: CropRect, image: ImageSize): Margins => ({
  left: rect.minX,
  top: rect.minY,
  right: image.width - rect.maxX,
  bottom: image.height - rect.maxY,
});

/** Whether the rectangle is the whole image, so there is nothing to crop. */
export const isFull = (rect: CropRect, image: ImageSize): boolean => rect.minX <= 0 && rect.minY <= 0 && rect.maxX >= image.width && rect.maxY >= image.height;

/** The rule-of-thirds guide lines, in image pixels (not rounded: they are a display aid). */
export function thirdsLines(rect: CropRect): { xs: number[]; ys: number[] } {
  const w = widthOf(rect);
  const h = heightOf(rect);
  return { xs: [rect.minX + w / 3, rect.minX + (w * 2) / 3], ys: [rect.minY + h / 3, rect.minY + (h * 2) / 3] };
}

/** The grab reach actually used for `requested` image pixels: capped at a third of the shorter side, so the middle of a small rectangle stays its body. */
export const effectiveTolerance = (rect: CropRect, requested: number): number => Math.min(requested, Math.min(widthOf(rect), heightOf(rect)) / 3);

/** The largest share of the shorter side an arm of the centre cross may reach from the centre. */
export const CENTRE_CROSS_MAX_ARM_SHARE = 0.25;

/** The arm length of the centre cross for `requested` image pixels: capped at a quarter of the shorter side. Display only. */
export const centreCrossArm = (rect: CropRect, requested: number): number => Math.min(requested, Math.min(widthOf(rect), heightOf(rect)) * CENTRE_CROSS_MAX_ARM_SHARE);

/**
 * What lies under the image position (x, y): a corner, an edge (only along its own length, `tolerance` image pixels wide), the inside, or
 * nothing. Corners win over edges and edges over the inside, so a small rectangle can always be grabbed and resized.
 */
export function handleAt(rect: CropRect, x: number, y: number, requested: number): CropHandle | null {
  const tolerance = effectiveTolerance(rect, requested);
  const near = (edge: number, position: number): boolean => Math.abs(edge - position) <= tolerance;
  const alongX = x >= rect.minX - tolerance && x <= rect.maxX + tolerance;
  const alongY = y >= rect.minY - tolerance && y <= rect.maxY + tolerance;
  if (near(rect.minX, x) && near(rect.minY, y)) return "topLeft";
  if (near(rect.maxX, x) && near(rect.minY, y)) return "topRight";
  if (near(rect.maxX, x) && near(rect.maxY, y)) return "bottomRight";
  if (near(rect.minX, x) && near(rect.maxY, y)) return "bottomLeft";
  if (near(rect.minY, y) && alongX) return "top";
  if (near(rect.maxY, y) && alongX) return "bottom";
  if (near(rect.minX, x) && alongY) return "left";
  if (near(rect.maxX, x) && alongY) return "right";
  if (x > rect.minX && x < rect.maxX && y > rect.minY && y < rect.maxY) return "body";
  return null;
}

const movesLeft = (handle: CropHandle): boolean => handle === "left" || handle === "topLeft" || handle === "bottomLeft";
const movesRight = (handle: CropHandle): boolean => handle === "right" || handle === "topRight" || handle === "bottomRight";
const movesTop = (handle: CropHandle): boolean => handle === "top" || handle === "topLeft" || handle === "topRight";
const movesBottom = (handle: CropHandle): boolean => handle === "bottom" || handle === "bottomLeft" || handle === "bottomRight";

/**
 * The rectangle with `handle` moved by (dx, dy) image pixels (rounded to whole pixels): an edge or corner moves only the edges it names,
 * stopping at the image and `MINIMUM_SIZE` short of the opposite edge; the body moves as a whole and stays inside the image. With an
 * `aspect` the edges and corners keep that shape.
 */
export function dragged(rect: CropRect, handle: CropHandle, dx: number, dy: number, image: ImageSize, aspect: CropAspect | null = null): CropRect {
  if (aspect && handle !== "body") return resized(rect, handle, dx, dy, image, aspect);
  const stepX = round(dx);
  const stepY = round(dy);
  const result = { ...rect };
  if (handle === "body") {
    result.minX = clamp(rect.minX + stepX, 0, Math.max(image.width - widthOf(rect), 0));
    result.minY = clamp(rect.minY + stepY, 0, Math.max(image.height - heightOf(rect), 0));
    result.maxX = result.minX + widthOf(rect);
    result.maxY = result.minY + heightOf(rect);
    return result;
  }
  if (movesLeft(handle)) result.minX = clamp(rect.minX + stepX, 0, rect.maxX - MINIMUM_SIZE);
  if (movesRight(handle)) result.maxX = clamp(rect.maxX + stepX, Math.min(rect.minX + MINIMUM_SIZE, image.width), image.width);
  if (movesTop(handle)) result.minY = clamp(rect.minY + stepY, 0, rect.maxY - MINIMUM_SIZE);
  if (movesBottom(handle)) result.maxY = clamp(rect.maxY + stepY, Math.min(rect.minY + MINIMUM_SIZE, image.height), image.height);
  return result;
}

/** The rectangle between two image positions, whichever way it is dragged, kept inside the image; null while a side is still below `MINIMUM_SIZE`. */
export function drawn(x0: number, y0: number, x1: number, y1: number, image: ImageSize, aspect: CropAspect | null = null): CropRect | null {
  if (aspect) return drawnWithAspect(x0, y0, x1, y1, image, aspect);
  const ax = clamp(round(x0), 0, image.width);
  const bx = clamp(round(x1), 0, image.width);
  const ay = clamp(round(y0), 0, image.height);
  const by = clamp(round(y1), 0, image.height);
  const rect = { minX: Math.min(ax, bx), minY: Math.min(ay, by), maxX: Math.max(ax, bx), maxY: Math.max(ay, by) };
  return widthOf(rect) >= MINIMUM_SIZE && heightOf(rect) >= MINIMUM_SIZE ? rect : null;
}

// MARK: Fixed aspect ratio

/**
 * The rectangle reshaped to `aspect`: the same area and the same centre, in the same orientation, so switching between formats neither
 * shrinks it nor throws it around. Cut down only where the image is too small for that area, grown where the area would leave a side below
 * `MINIMUM_SIZE`, and slid inside the image where the centre would push it past an edge.
 */
export function fitted(rect: CropRect, aspect: CropAspect, image: ImageSize): CropRect {
  const ratio = aspectRatio(aspect, heightOf(rect) > widthOf(rect));
  const smallest = Math.max(MINIMUM_SIZE, MINIMUM_SIZE * ratio);
  const reshaped = Math.min(Math.max(Math.sqrt(widthOf(rect) * heightOf(rect) * ratio), smallest), image.width, image.height * ratio);
  const w = Math.max(round(reshaped), 1);
  const h = Math.max(round(reshaped / ratio), 1);
  const x = clamp(round((rect.minX + rect.maxX) / 2 - w / 2), 0, image.width - w);
  const y = clamp(round((rect.minY + rect.maxY) / 2 - h / 2), 0, image.height - h);
  return { minX: x, minY: y, maxX: x + w, maxY: y + h };
}

/**
 * An edge or corner dragged with the shape fixed. A corner keeps the opposite corner and follows the pointer along whichever axis it has
 * moved further; an edge keeps the opposite edge and grows the other side evenly around its middle. It stops at the image and at
 * `MINIMUM_SIZE`, and the height is whole pixels rounded from the width, so the shape is exact to half a pixel.
 */
function resized(rect: CropRect, handle: CropHandle, dx: number, dy: number, image: ImageSize, aspect: CropAspect): CropRect {
  const ratio = aspectRatio(aspect, heightOf(rect) > widthOf(rect));
  const smallest = Math.max(MINIMUM_SIZE, MINIMUM_SIZE * ratio);
  const left = movesLeft(handle);
  const right = movesRight(handle);
  const top = movesTop(handle);
  const bottom = movesBottom(handle);

  if ((left || right) && (top || bottom)) {
    // The corner that stays, and which way the rectangle grows from it.
    const anchorX = left ? rect.maxX : rect.minX;
    const anchorY = top ? rect.maxY : rect.minY;
    const signX = left ? -1 : 1;
    const signY = top ? -1 : 1;
    const pointerX = (left ? rect.minX : rect.maxX) + dx;
    const pointerY = (top ? rect.minY : rect.maxY) + dy;
    let w = Math.max((pointerX - anchorX) * signX, (pointerY - anchorY) * signY * ratio, smallest);
    w = Math.min(w, signX > 0 ? image.width - anchorX : anchorX, (signY > 0 ? image.height - anchorY : anchorY) * ratio);
    const wi = round(w);
    const hi = round(wi / ratio);
    return {
      minX: signX > 0 ? anchorX : anchorX - wi,
      minY: signY > 0 ? anchorY : anchorY - hi,
      maxX: signX > 0 ? anchorX + wi : anchorX,
      maxY: signY > 0 ? anchorY + hi : anchorY,
    };
  }
  if (left || right) {
    const anchorX = left ? rect.maxX : rect.minX;
    const signX = left ? -1 : 1;
    const centreY = (rect.minY + rect.maxY) / 2;
    let w = Math.max(((left ? rect.minX : rect.maxX) + dx - anchorX) * signX, smallest);
    w = Math.min(w, signX > 0 ? image.width - anchorX : anchorX, 2 * Math.min(centreY, image.height - centreY) * ratio);
    const wi = round(w);
    const hi = round(wi / ratio);
    const y = clamp(round(centreY - hi / 2), 0, image.height - hi);
    return { minX: signX > 0 ? anchorX : anchorX - wi, minY: y, maxX: signX > 0 ? anchorX + wi : anchorX, maxY: y + hi };
  }
  const anchorY = top ? rect.maxY : rect.minY;
  const signY = top ? -1 : 1;
  const centreX = (rect.minX + rect.maxX) / 2;
  let h = Math.max(((top ? rect.minY : rect.maxY) + dy - anchorY) * signY, smallest / ratio);
  h = Math.min(h, signY > 0 ? image.height - anchorY : anchorY, (2 * Math.min(centreX, image.width - centreX)) / ratio);
  const hi = round(h);
  const wi = round(hi * ratio);
  const x = clamp(round(centreX - wi / 2), 0, image.width - wi);
  return { minX: x, minY: signY > 0 ? anchorY : anchorY - hi, maxX: x + wi, maxY: signY > 0 ? anchorY + hi : anchorY };
}

/** A new rectangle of a fixed shape: it starts at the first position and grows toward the second, lying or standing as the drag is wider or taller. */
function drawnWithAspect(x0: number, y0: number, x1: number, y1: number, image: ImageSize, aspect: CropAspect): CropRect | null {
  const startX = clamp(round(x0), 0, image.width);
  const startY = clamp(round(y0), 0, image.height);
  const endX = clamp(round(x1), 0, image.width);
  const endY = clamp(round(y1), 0, image.height);
  const acrossX = Math.abs(endX - startX);
  const acrossY = Math.abs(endY - startY);
  const ratio = aspectRatio(aspect, acrossY > acrossX);
  const growsRight = endX >= startX;
  const growsDown = endY >= startY;
  let w = Math.max(acrossX, acrossY * ratio);
  w = Math.min(w, growsRight ? image.width - startX : startX, (growsDown ? image.height - startY : startY) * ratio);
  const wi = round(w);
  const hi = round(wi / ratio);
  if (wi < MINIMUM_SIZE || hi < MINIMUM_SIZE) return null;
  return { minX: growsRight ? startX : startX - wi, minY: growsDown ? startY : startY - hi, maxX: growsRight ? startX + wi : startX, maxY: growsDown ? startY + hi : startY };
}

// MARK: The Crop module's parameters

const MARGIN_IDS = { left: "left", top: "top", right: "right", bottom: "bottom" } as const;

const numberOr = (values: ParameterValues, id: string): number => {
  const value = values[id];
  return value !== undefined && "number" in value ? value.number : 0;
};

/** The four margins in the values of the Crop module, rounded to whole pixels. */
export const marginsFromValues = (values: ParameterValues): Margins => ({
  left: Math.round(numberOr(values, MARGIN_IDS.left)),
  top: Math.round(numberOr(values, MARGIN_IDS.top)),
  right: Math.round(numberOr(values, MARGIN_IDS.right)),
  bottom: Math.round(numberOr(values, MARGIN_IDS.bottom)),
});

/** The values with the four margins of `rect` written into them. */
export function valuesWithRect(values: ParameterValues, rect: CropRect, image: ImageSize): ParameterValues {
  const margins = marginsOf(rect, image);
  return {
    ...values,
    [MARGIN_IDS.left]: { number: margins.left },
    [MARGIN_IDS.top]: { number: margins.top },
    [MARGIN_IDS.right]: { number: margins.right },
    [MARGIN_IDS.bottom]: { number: margins.bottom },
  };
}

/** The fixed shape the Format choice names; null for Free (and for values saved before the Format existed). */
export function aspectOfValues(values: ParameterValues): CropAspect | null {
  const format = values.aspect;
  if (format === undefined || !("choice" in format)) return null;
  switch (format.choice) {
    case "1:1": return SQUARE;
    case "2:3": return TWO_BY_THREE;
    case "3:4": return THREE_BY_FOUR;
    default: return null;
  }
}
