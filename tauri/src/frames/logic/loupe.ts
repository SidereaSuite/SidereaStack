// The geometry of the preview and its loupe (Swift `FramePreviewPane`): where the picture sits in its area, where a click lands in the
// frame, how big the loupe's panel is and which corner it takes so that it never covers the spot it magnifies.

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}
export type Corner = "bottomRight" | "bottomLeft" | "topRight" | "topLeft";

export const PANEL_PADDING = 12;
export const PANEL_HYSTERESIS = 24;
export const PANEL_MAX = 320;
export const PANEL_MIN = 64;
export const PANEL_STEP = 16;
export const ZOOMS: readonly number[] = [2, 4, 8];
export const DEFAULT_ZOOM = 4;

/** The picture fitted into an area, centred; the whole picture is shown. */
export function fit(areaWidth: number, areaHeight: number, pictureWidth: number, pictureHeight: number): Box {
  if (areaWidth <= 0 || areaHeight <= 0 || pictureWidth <= 0 || pictureHeight <= 0) return { x: 0, y: 0, width: 0, height: 0 };
  const scale = Math.min(areaWidth / pictureWidth, areaHeight / pictureHeight);
  const width = pictureWidth * scale;
  const height = pictureHeight * scale;
  return { x: (areaWidth - width) / 2, y: (areaHeight - height) / 2, width, height };
}

/** The side of the loupe's panel: at most 320, at most 0.6 of the shorter side of the area, a multiple of 16; `null` when it would be below 64. */
export function panelSide(areaWidth: number, areaHeight: number): number | null {
  const wanted = Math.min(PANEL_MAX, 0.6 * Math.min(areaWidth, areaHeight));
  const side = Math.floor(wanted / PANEL_STEP) * PANEL_STEP;
  return side >= PANEL_MIN ? side : null;
}

/** The position across and down the frame (0...1) a point in the area stands for; `null` outside the picture. */
export function positionAt(pointX: number, pointY: number, shown: Box): { x: number; y: number } | null {
  if (shown.width <= 0 || shown.height <= 0) return null;
  const x = (pointX - shown.x) / shown.width;
  const y = (pointY - shown.y) / shown.height;
  return { x: Math.min(1, Math.max(0, x)), y: Math.min(1, Math.max(0, y)) };
}

/** The square on the picture that shows which pixels the loupe magnifies (`region`, in frame pixels, as Rust answered it). */
export function markerBox(region: Box, frameWidth: number, frameHeight: number, shown: Box): Box {
  if (frameWidth <= 0 || frameHeight <= 0) return { x: 0, y: 0, width: 0, height: 0 };
  const scaleX = shown.width / frameWidth;
  const scaleY = shown.height / frameHeight;
  return { x: shown.x + region.x * scaleX, y: shown.y + region.y * scaleY, width: region.width * scaleX, height: region.height * scaleY };
}

/** Where the panel sits in a corner of the area. */
export function panelBox(corner: Corner, areaWidth: number, areaHeight: number, side: number, headerHeight: number): Box {
  const width = side;
  const height = side + headerHeight;
  const x = corner === "bottomRight" || corner === "topRight" ? areaWidth - width - PANEL_PADDING : PANEL_PADDING;
  const y = corner === "bottomRight" || corner === "bottomLeft" ? areaHeight - height - PANEL_PADDING : PANEL_PADDING;
  return { x, y, width, height };
}

const grown = (box: Box, by: number): Box => ({ x: box.x - by, y: box.y - by, width: box.width + 2 * by, height: box.height + 2 * by });
const overlaps = (a: Box, b: Box): boolean => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

const CORNERS: readonly Corner[] = ["bottomRight", "bottomLeft", "topRight", "topLeft"];

/** The corner for the panel. It stays where it is until the marker comes within the hysteresis of it, then it takes the first corner the marker
 * is clear of, so it does not jump back and forth while the marker moves along its edge. */
export function chooseCorner(current: Corner, areaWidth: number, areaHeight: number, side: number, headerHeight: number, marker: Box): Corner {
  const touches = (corner: Corner, by: number): boolean => overlaps(grown(panelBox(corner, areaWidth, areaHeight, side, headerHeight), by), marker);
  if (!touches(current, PANEL_HYSTERESIS)) return current;
  const clear = [current, ...CORNERS.filter((corner) => corner !== current)].find((corner) => corner !== current && !touches(corner, PANEL_HYSTERESIS));
  return clear ?? current;
}

/** Where the loupe stands after a step: `columns` and `rows` count steps of a quarter of the region it magnifies, at least two pixels. */
export function movedLoupe(position: { x: number; y: number }, columns: number, rows: number, region: Box, frameWidth: number, frameHeight: number): { x: number; y: number } {
  const pixels = (extent: number): number => Math.max(2, extent / 4);
  return {
    x: Math.min(1, Math.max(0, position.x + (columns * pixels(region.width)) / frameWidth)),
    y: Math.min(1, Math.max(0, position.y + (rows * pixels(region.height)) / frameHeight)),
  };
}
