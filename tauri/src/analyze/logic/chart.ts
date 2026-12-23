// The geometry of the night chart (Swift `NightChartView`): where a value or a time sits in the plot, which points a marquee holds and how
// a drag of the limit handle maps to a value. Rust computes the scale (`analyze/chart.rs`); this only places.

import type { Chart, ChartPoint } from "../types";

export interface Plot {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The plot inside the chart's box: room on the left for the value labels, below for the time labels. */
export function plotOf(width: number, height: number, hasDates: boolean, scale = 1): Plot {
  const left = 64 * scale;
  const top = 18 * scale;
  const bottom = (hasDates ? 34 : 22) * scale;
  return { left, top, width: Math.max(0, width - left - 12), height: Math.max(0, height - top - bottom) };
}

/** The x of a chart position (0...axisLength) in the plot. */
export const xOf = (plot: Plot, chart: Pick<Chart, "axisLength">, position: number): number => plot.left + (position / Math.max(1, chart.axisLength)) * plot.width;

/** The y of a value in the plot; the better side of a "higher is better" metric is up. */
export function yOf(plot: Plot, chart: Pick<Chart, "yMin" | "yMax">, value: number): number {
  const span = chart.yMax - chart.yMin || 1;
  return plot.top + plot.height - ((value - chart.yMin) / span) * plot.height;
}

/** The value at a y in the plot, the inverse of `yOf`. */
export function valueAt(plot: Plot, chart: Pick<Chart, "yMin" | "yMax">, y: number): number {
  const span = chart.yMax - chart.yMin || 1;
  return chart.yMin + ((plot.top + plot.height - y) / Math.max(1, plot.height)) * span;
}

export interface Rect {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** The points inside a marquee (corners in any order), by url. */
export function pointsIn(plot: Plot, chart: Chart, marquee: Rect): string[] {
  const left = Math.min(marquee.x1, marquee.x2);
  const right = Math.max(marquee.x1, marquee.x2);
  const top = Math.min(marquee.y1, marquee.y2);
  const bottom = Math.max(marquee.y1, marquee.y2);
  return chart.points
    .filter((point) => {
      const x = xOf(plot, chart, point.x);
      const y = yOf(plot, chart, point.value);
      return x >= left && x <= right && y >= top && y <= bottom;
    })
    .map((point) => point.url);
}

/** The point nearest to a position within `radius`, for a click. */
export function nearest(plot: Plot, chart: Chart, x: number, y: number, radius = 10): ChartPoint | null {
  let best: ChartPoint | null = null;
  let bestDistance = radius * radius;
  for (const point of chart.points) {
    const dx = xOf(plot, chart, point.x) - x;
    const dy = yOf(plot, chart, point.value) - y;
    const distance = dx * dx + dy * dy;
    if (distance <= bestDistance) {
      best = point;
      bestDistance = distance;
    }
  }
  return best;
}

/** The distance of a y from the plot's worse edge in points, which `analyze_limit_drag` turns into a limit. */
export function distanceFromWorseEdge(plot: Plot, chart: Pick<Chart, "higherIsBetter">, y: number): number {
  return chart.higherIsBetter ? plot.top + plot.height - y : y - plot.top;
}

/** The selection after a marquee: it replaces the selection, Shift or Command/Control adds to it. */
export function afterMarquee(current: ReadonlySet<string>, inside: readonly string[], additive: boolean): Set<string> {
  return additive ? new Set([...current, ...inside]) : new Set(inside);
}

export type Shape = "circle" | "square" | "triangle" | "invertedTriangle" | "plus" | "diamond";
/** The shapes of the comparison groups; the diamond is the mark of a marked frame and never one of them. */
export const SHAPES: readonly Shape[] = ["circle", "square", "triangle", "invertedTriangle", "plus"];
export const shapeOf = (series: number): Shape => SHAPES[series % SHAPES.length];

/** The SVG path of a marker of `shape` centred at x, y with half size r (the marker is 2r wide, as the Swift app's 8 pt). */
export function markerPath(shape: Shape, x: number, y: number, r: number): string {
  switch (shape) {
    case "circle":
      return `M ${x - r} ${y} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0 Z`;
    case "square": {
      const side = r * 0.84;
      return `M ${x - side} ${y - side} h ${2 * side} v ${2 * side} h ${-2 * side} Z`;
    }
    case "triangle":
      return `M ${x} ${y - r} L ${x + r} ${y + r} L ${x - r} ${y + r} Z`;
    case "invertedTriangle":
      return `M ${x - r} ${y - r} L ${x + r} ${y - r} L ${x} ${y + r} Z`;
    case "plus": {
      const arm = (2 * r) / 3;
      return `M ${x - r + arm} ${y - r} h ${arm} v ${arm} h ${arm} v ${arm} h ${-arm} v ${arm} h ${-arm} v ${-arm} h ${-arm} v ${-arm} h ${arm} Z`;
    }
    case "diamond": {
      // A square of the marker's size, turned by 45 degrees and scaled by 0.8.
      const reach = r * Math.SQRT2 * 0.8;
      return `M ${x} ${y - reach} L ${x + reach} ${y} L ${x} ${y + reach} L ${x - reach} ${y} Z`;
    }
  }
}

/** How a limit value reads: percent for the signal, else up to three decimals. */
export function limitText(metric: string, value: number, locale?: string): string {
  if (metric === "signal") return `${Math.round(value * 100)} %`;
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 3 }).format(value);
}

/** Where the limit handle sits: the better side of the line, just inside the plot, so it never covers the shaded part. */
export function handleTop(plot: Plot, higherIsBetter: boolean, lineY: number | null, height = 16): number {
  const edge = higherIsBetter ? plot.top + plot.height : plot.top;
  const line = lineY ?? edge;
  const wanted = line + (higherIsBetter ? -height : 0);
  return Math.min(Math.max(wanted, plot.top), plot.top + plot.height - height);
}
