// The pixel crosshair (SIDEREA-269): a pixel of the image that the keyboard marks, so the values of a pixel are reachable without a pointer.
// Everything here is plain arithmetic on the view, so the movement and the clamping are tested without a window.

import type { ReadoutDto } from "../api";
import { t } from "../i18n";
import { clampPan, imagePosition, imageToScreen, type Size, type View } from "./viewport";

export interface Pixel {
  x: number;
  y: number;
}

/** The part of a key event the crosshair reads. */
export interface CrosshairKeyLike {
  key: string;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  ctrlKey: boolean;
}

/** One press of an arrow key with Alt moves one pixel, with Shift ten (Swift: `ImageScrollView.keyDown`). */
export const CROSSHAIR_STEP = 1;
export const CROSSHAIR_JUMP = 10;

/** The share of the shorter side of the area that the crosshair keeps clear of the edge. */
const EDGE_MARGIN = 0.1;

const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

/** The move an arrow key with Alt asks for, or `null`. Command or Control with Alt is not ours: ⌥⌘ and the arrows switch image windows. */
export function crosshairKey(event: CrosshairKeyLike): { dx: number; dy: number } | null {
  const arrow = ARROWS[event.key];
  if (!arrow || !event.altKey || event.metaKey || event.ctrlKey) return null;
  const step = event.shiftKey ? CROSSHAIR_JUMP : CROSSHAIR_STEP;
  return { dx: arrow[0] * step, dy: arrow[1] * step };
}

/** The pixel nearest to `pixel` that lies on the image. */
export function clampToImage(pixel: Pixel, image: Size): Pixel {
  return {
    x: Math.min(Math.max(pixel.x, 0), Math.max(image.w - 1, 0)),
    y: Math.min(Math.max(pixel.y, 0), Math.max(image.h - 1, 0)),
  };
}

/** The image pixel in the middle of the area, where a new crosshair starts; on the image even when the middle of the area is not. */
export function visibleCenterPixel(view: View, box: Size, image: Size, dpr: number): Pixel {
  const middle = imagePosition(view, box.w / 2, box.h / 2, dpr);
  return clampToImage({ x: Math.floor(middle.x), y: Math.floor(middle.y) }, image);
}

/** The crosshair after a move: from where it is, or from `start` when there is none yet, and never off the image. */
export function movedCrosshair(current: Pixel | null, dx: number, dy: number, start: Pixel, image: Size): Pixel {
  const from = current ?? start;
  return clampToImage({ x: from.x + dx, y: from.y + dy }, image);
}

/**
 * The view that keeps the crosshair on screen: the same view while its pixel is clear of the edge of the area, else the image moved so that
 * the pixel is in the middle (as far as the image can be moved).
 */
export function viewKeepingVisible(view: View, box: Size, image: Size, dpr: number, pixel: Pixel): View {
  const margin = Math.min(box.w, box.h) * EDGE_MARGIN;
  const at = imageToScreen(view, pixel.x + 0.5, pixel.y + 0.5, dpr);
  if (at.x >= margin && at.x <= box.w - margin && at.y >= margin && at.y <= box.h - margin) return view;
  return clampPan({ ...view, x: view.x + box.w / 2 - at.x, y: view.y + box.h / 2 - at.y }, box, image, dpr);
}

/**
 * The path of the crosshair in CSS pixels of the area: two lines through the middle of the pixel across the whole area, with a gap around the
 * pixel so it stays visible (Swift: `ImageCanvas.crosshairLines`).
 */
export function crosshairPath(view: View, box: Size, dpr: number, pixel: Pixel): string {
  const at = imageToScreen(view, pixel.x + 0.5, pixel.y + 0.5, dpr);
  const gap = Math.max(6, view.scale / dpr / 2 + 3);
  const { x, y } = at;
  return `M0 ${y}H${x - gap}M${x + gap} ${y}H${box.w}M${x} 0V${y - gap}M${x} ${y + gap}V${box.h}`;
}

/** The same as a sentence, for the live region a screen reader reads when the crosshair moves. */
export function crosshairSpokenText(readout: ReadoutDto): string {
  return t("Pixel %lld, %lld: %@", readout.x, readout.y, readout.channels.map((channel) => `${channel.label} ${channel.value}`).join(", "));
}

/** The position and the values of a pixel as the status bar shows them. */
export function crosshairReadoutText(readout: ReadoutDto): string {
  return `${readout.x} / ${readout.y}   ${readout.channels.map((channel) => `${channel.label} ${channel.value}`).join("  ")}`;
}
