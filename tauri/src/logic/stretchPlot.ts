// The geometry of the Stretch panel's plots and triangle sliders (SIDEREA-272; Swift: `StretchViewport` in SidereaCore and the drawing code of
// `StretchHistogramPlot` and `StretchTriangleSliders`): which part of 0...1 a plot shows, where a level lies on it, which triangle a drag
// takes hold of, and the paths of the columns and of the curve. Pure functions, no DOM.

import type { StretchHandle } from "./stretchControls";

/** The part of 0...1 the plots show and how tall the histograms are drawn: x zoom 1...128 around a point, y zoom 1...100, panned. */
export interface StretchViewport {
  xZoom: number;
  yZoom: number;
  /** The left edge of the visible range, between 0 and `1 - span`. */
  start: number;
}

export const MAX_X_ZOOM = 128;
export const MAX_Y_ZOOM = 100;

export const initialViewport = (): StretchViewport => ({ xZoom: 1, yZoom: 1, start: 0 });
export const isInitialViewport = (viewport: StretchViewport): boolean => viewport.xZoom === 1 && viewport.yZoom === 1 && viewport.start === 0;

const clamp = (value: number, low: number, high: number): number => Math.min(Math.max(value, low), high);

/** The width of the visible range. */
export const spanOf = (viewport: StretchViewport): number => 1 / viewport.xZoom;

/** The visible range as `[from, to]`. */
export function rangeOf(viewport: StretchViewport): [number, number] {
  return [viewport.start, viewport.start + spanOf(viewport)];
}

/** Zooms x by `factor`, keeping the point at `anchor` (0...1 of the visible width) where it is. */
export function zoomX(viewport: StretchViewport, factor: number, anchor: number): StretchViewport {
  const span = spanOf(viewport);
  const pointer = viewport.start + anchor * span;
  const xZoom = clamp(viewport.xZoom * factor, 1, MAX_X_ZOOM);
  const newSpan = 1 / xZoom;
  return { ...viewport, xZoom, start: clamp(pointer - anchor * newSpan, 0, 1 - newSpan) };
}

export const zoomY = (viewport: StretchViewport, factor: number): StretchViewport => ({ ...viewport, yZoom: clamp(viewport.yZoom * factor, 1, MAX_Y_ZOOM) });

/** Moves the visible range so that the content follows a drag of `fraction` of the visible width to the right. */
export function pan(viewport: StretchViewport, fraction: number): StretchViewport {
  const span = spanOf(viewport);
  return { ...viewport, start: clamp(viewport.start - fraction * span, 0, 1 - span) };
}

// MARK: Levels on the plot

/** The x position of a level on a plot of `width`; a level outside the visible range sits at the edge (and is dimmed by the caller). */
export function levelX(level: number, range: readonly [number, number], width: number): number {
  const span = range[1] - range[0];
  return span > 0 ? clamp((level - range[0]) / span, 0, 1) * width : 0;
}

/** The level at an x position of a plot of `width`, inside the visible range. */
export function levelAtX(x: number, range: readonly [number, number], width: number): number {
  if (width <= 0) return range[0];
  return range[0] + clamp(x / width, 0, 1) * (range[1] - range[0]);
}

export const inRange = (level: number, range: readonly [number, number]): boolean => level >= range[0] && level <= range[1];

/** A step of an arrow key and of Shift + arrow key as a part of the value range. */
export const SMALL_STEP = 0.0005;
export const LARGE_STEP = 0.01;

/**
 * The triangle a drag that starts at `x` takes hold of: the nearest one within `reach` pixels, the later one when two sit on the same spot
 * (it is drawn on top). `offset` is the distance from its centre to the pointer, so it does not jump. Markers outside the visible range
 * cannot be picked.
 */
export function pickHandle(
  handles: readonly StretchHandle[],
  range: readonly [number, number],
  x: number,
  width: number,
  reach: number,
): { id: string; offset: number } | null {
  let best: { id: string; offset: number; distance: number } | null = null;
  for (const handle of handles) {
    if (!inRange(handle.level, range)) continue;
    const centre = levelX(handle.level, range, width);
    const distance = Math.abs(centre - x);
    // `<=` so that of two on the same spot the later one wins.
    if (distance <= reach && (best === null || distance <= best.distance)) best = { id: handle.id, offset: centre - x, distance };
  }
  return best ? { id: best.id, offset: best.offset } : null;
}

// MARK: Axis

/** How many decimals the ticks of a visible range need to tell them apart. */
export const axisDecimals = (range: readonly [number, number]): number => {
  const span = range[1] - range[0];
  return span >= 0.5 ? 2 : span >= 0.05 ? 3 : span >= 0.005 ? 4 : 5;
};

/** The five ticks under a plot: the value, as text, and where it sits (0...1 of the width). */
export function axisTicks(range: readonly [number, number]): { fraction: number; text: string }[] {
  const decimals = axisDecimals(range);
  return [0, 1, 2, 3, 4].map((step) => ({ fraction: step / 4, text: (range[0] + (step / 4) * (range[1] - range[0])).toFixed(decimals) }));
}

/** "4:1", or "1.5:1" while a step of the buttons and the wheel is in between. */
export const zoomRatio = (zoom: number): string => `${Number(zoom.toFixed(1))}:1`;

// MARK: Paths

/** The tallest column over all channels: what the y zoom scales against (0 for an empty plot). */
export function plotPeak(channels: readonly (readonly number[])[]): number {
  let peak = 0;
  for (const columns of channels) for (const value of columns) if (value > peak) peak = value;
  return peak;
}

/** The line of one channel's columns over a plot of `width` x `height`, y up; what leaves the plot at the top is cut off. */
export function columnsLine(columns: readonly number[], peak: number, yZoom: number, width: number, height: number): string {
  if (columns.length === 0 || peak <= 0) return "";
  const step = width / columns.length;
  return columns
    .map((value, index) => {
      const scaled = Math.min((value / peak) * yZoom, 1);
      return `${index === 0 ? "M" : "L"}${((index + 0.5) * step).toFixed(2)} ${(height - scaled * height).toFixed(2)}`;
    })
    .join(" ");
}

/** The same line closed down to the bottom of the plot, for the fill. */
export function columnsArea(columns: readonly number[], peak: number, yZoom: number, width: number, height: number): string {
  const line = columnsLine(columns, peak, yZoom, width, height);
  return line === "" ? "" : `${line} L${width} ${height} L0 ${height} Z`;
}

/** The transfer curve, the samples (0...1 outputs) spread over the plot's width. */
export function curveLine(outputs: readonly number[], width: number, height: number): string {
  if (outputs.length < 2) return "";
  return outputs
    .map((output, index) => `${index === 0 ? "M" : "L"}${((index / (outputs.length - 1)) * width).toFixed(2)} ${(height - clamp(output, 0, 1) * height).toFixed(2)}`)
    .join(" ");
}

// MARK: Clipping

/** How many values of one channel lie outside its levels (Rust: `ClippingDto`). */
export interface ClippingCount {
  below: number;
  above: number;
  total: number;
}

/**
 * What the readout "Clipped n · p %" shows for a marker: on RGB/K of a colour image the three channels count together (the percent is of
 * one channel, so up to 300 %); with a channel only that channel. Null while nothing is measured.
 */
export function clippedSummary(
  counts: readonly ClippingCount[],
  marker: "shadows" | "highlights",
  channelIndex: number | null,
): { clipped: number; fraction: number; combined: boolean } | null {
  if (counts.length === 0) return null;
  let used: readonly ClippingCount[];
  if (channelIndex !== null) {
    const own = counts[channelIndex];
    if (!own) return null;
    used = [own];
  } else used = counts;
  const clipped = used.reduce((sum, count) => sum + (marker === "shadows" ? count.below : count.above), 0);
  const total = Math.max(used[0]?.total ?? 0, 1);
  return { clipped, fraction: clipped / total, combined: used.length > 1 };
}
