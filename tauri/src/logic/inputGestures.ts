// What the wheel and the trackpad do in the image area, per system.
//
// Like the Swift app on the Mac: two fingers on the trackpad move the image, a pinch zooms, Command or Option with the scroll zooms.
// Like the Windows app: the wheel moves the image up and down, Shift with it sideways, Ctrl with it zooms.
// The web views differ in how they report a pinch: WebView2 and WebKitGTK send a wheel event with Ctrl held, WebKit on the Mac sends
// gesture events (`gesturechange` with a `scale`).

import type { Platform } from "./platform";
import { wheelFactor } from "./viewport";

/** The part of a wheel event the rules read. */
export interface WheelLike {
  deltaX: number;
  deltaY: number;
  /** 0 pixels, 1 lines, 2 pages. */
  deltaMode: number;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export type WheelAction = { kind: "zoom"; factor: number } | { kind: "pan"; dx: number; dy: number };

/** CSS pixels one line of a wheel moves the image, and one page. */
const LINE = 40;
const PAGE = 400;
/** One notch of a mouse wheel zooms by this factor (Windows app: 1.25 per notch). */
const NOTCH_ZOOM = 1.25;

/** Notches of a mouse wheel: 100 pixels, 3 lines or one page is one. */
function notches(deltaY: number, deltaMode: number): number {
  if (deltaMode === 1) return deltaY / 3;
  if (deltaMode === 2) return deltaY;
  return deltaY / 100;
}

/**
 * A pinch arrives as a wheel event with Ctrl held and small fractional deltas; the wheel of a mouse with Ctrl held arrives in whole
 * notches (100 pixels or more, or in lines). The two zoom at different rates.
 */
const isNotch = (event: WheelLike): boolean => event.deltaMode !== 0 || Math.abs(event.deltaY) >= 50;

/** What one wheel event does on a platform: zoom around the pointer, or move the image by (dx, dy) CSS pixels. */
export function wheelAction(event: WheelLike, platform: Platform): WheelAction {
  const mac = platform === "mac";
  // Ctrl: a pinch on WebView2, Ctrl and the wheel of a mouse.
  if (event.ctrlKey) {
    if (isNotch(event)) return { kind: "zoom", factor: Math.pow(NOTCH_ZOOM, -Math.sign(event.deltaY) * Math.abs(notches(event.deltaY, event.deltaMode))) };
    return { kind: "zoom", factor: wheelFactor(event) };
  }
  // The Mac zooms with Command or Option and the scroll, as the preview of the Analyze step of the Swift app does.
  if (mac && (event.metaKey || event.altKey)) return { kind: "zoom", factor: wheelFactor({ deltaY: event.deltaY, deltaMode: event.deltaMode, ctrlKey: false }) };
  const unit = event.deltaMode === 1 ? LINE : event.deltaMode === 2 ? PAGE : 1;
  // The image follows the fingers: the content moves the way the scroll deltas point away from.
  let dx = 0 - event.deltaX * unit;
  let dy = 0 - event.deltaY * unit;
  // Shift turns the wheel sideways; the Mac does that itself for a mouse (it sends deltaX), Windows and Linux leave it to the app.
  if (!mac && event.shiftKey && event.deltaX === 0) {
    dx = dy;
    dy = 0;
  }
  return { kind: "pan", dx, dy };
}

/** The zoom factor of one `gesturechange` event of a pinch: `scale` counts from the start of the gesture, so the step is the ratio to the last one. */
export function gestureFactor(previousScale: number, scale: number): number {
  if (!(previousScale > 0) || !Number.isFinite(scale) || scale <= 0) return 1;
  return scale / previousScale;
}

/** The zoom stops the zoom buttons and the menu step through (the Swift app's ladder), as device pixels per image pixel. */
export const ZOOM_LADDER: readonly number[] = [0.05, 0.1, 0.125, 0.25, 0.5, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32];

/** The next stop above or below the current zoom, or `null` beyond the ladder. */
export function nextZoomStop(scale: number, zoomIn: boolean): number | null {
  if (zoomIn) return ZOOM_LADDER.find((stop) => stop > scale * 1.001) ?? null;
  return [...ZOOM_LADDER].reverse().find((stop) => stop < scale / 1.001) ?? null;
}
