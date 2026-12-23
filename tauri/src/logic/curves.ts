// Tone curves of a curve parameter, point by point (Rust: `stack_core::ToneCurve` and `ToneCurveSet`, whose JSON this reads and writes).
// The editor only draws and forwards the pointer; what a hit, an insert, a move and a delete do lives here, ported from the Rust
// functions so the plot shows the curve the module will apply.

export interface CurvePoint {
  x: number;
  y: number;
}
export interface ToneCurve {
  points: CurvePoint[];
}
export interface ToneCurveSet {
  master: ToneCurve;
  red: ToneCurve;
  green: ToneCurve;
  blue: ToneCurve;
  pivot: number;
}
export type CurveChannel = "master" | "red" | "green" | "blue";

export const POINT_COUNT = { min: 2, max: 16 };
/** Two neighbouring inputs stay at least this far apart, so a point cannot be dragged onto or past its neighbour. */
export const MINIMUM_POINT_GAP = 0.001;
export const DEFAULT_PIVOT = 0.25;
export const PIVOT_RANGE = { min: 0.02, max: 0.9 };

export const identityCurve = (): ToneCurve => ({ points: [{ x: 0, y: 0 }, { x: 1, y: 1 }] });

export const isIdentity = (curve: ToneCurve): boolean => curve.points.every((point) => point.x === point.y);

const clamp = (value: number, low: number, high: number): number => Math.min(Math.max(value, low), high);

/** A gentle S-curve through (0, 0), a shadow point below the diagonal, the `pivot` on it, a highlight point above and (1, 1). */
export function sCurve(pivot: number, strength: number): ToneCurve {
  const p = clamp(pivot, PIVOT_RANGE.min, PIVOT_RANGE.max);
  const s = clamp(strength, 0, 0.95);
  const shadowX = p / 2;
  const highlightX = (1 + p) / 2;
  return {
    points: [
      { x: 0, y: 0 },
      { x: shadowX, y: shadowX * (1 - s) },
      { x: p, y: p },
      { x: highlightX, y: highlightX + s * (1 - highlightX) },
      { x: 1, y: 1 },
    ],
  };
}

export const sCurves = (pivot: number, strength: number): ToneCurveSet => ({
  master: sCurve(pivot, strength),
  red: sCurve(pivot, strength),
  green: sCurve(pivot, strength),
  blue: sCurve(pivot, strength),
  pivot,
});

/** The share of the way to the corner that the shadow and highlight point of a preset move. */
export const PRESETS = { light: 0.15, medium: 0.3, strong: 0.5 } as const;
export type Preset = keyof typeof PRESETS;

/** A preset of fixed strength around the current pivot, replacing every curve. */
export const applyingPreset = (set: ToneCurveSet, preset: Preset): ToneCurveSet => sCurves(set.pivot, PRESETS[preset]);

/** The same curves with the pivot placed elsewhere (the automatic pivot of the image): rebuilt as a light S-curve around it. */
export const withPivot = (_set: ToneCurveSet, pivot: number): ToneCurveSet => sCurves(clamp(pivot, PIVOT_RANGE.min, PIVOT_RANGE.max), PRESETS.light);

export const resetting = (set: ToneCurveSet, channel: CurveChannel): ToneCurveSet => ({ ...set, [channel]: identityCurve() });

/** Tangents after Fritsch and Carlson (monotone, no overshoot). */
function tangentsOf(points: readonly CurvePoint[]): number[] {
  const count = points.length;
  const slopes = points.slice(1).map((point, index) => (point.y - points[index]!.y) / (point.x - points[index]!.x));
  const tangents = new Array<number>(count).fill(0);
  tangents[0] = slopes[0]!;
  tangents[count - 1] = slopes[count - 2]!;
  for (let index = 1; index < count - 1; index++) {
    const before = slopes[index - 1]!;
    const after = slopes[index]!;
    tangents[index] = before * after > 0 ? (before + after) / 2 : 0;
  }
  slopes.forEach((slope, index) => {
    if (slope === 0) {
      tangents[index] = 0;
      tangents[index + 1] = 0;
      return;
    }
    const alpha = tangents[index]! / slope;
    const beta = tangents[index + 1]! / slope;
    const length = Math.hypot(alpha, beta);
    if (length > 3) {
      tangents[index] = ((3 * alpha) / length) * slope;
      tangents[index + 1] = ((3 * beta) / length) * slope;
    }
  });
  return tangents;
}

/** The output for `input` (clamped to 0...1): the monotone cubic through the points. */
export function valueAt(curve: ToneCurve, input: number): number {
  const points = curve.points;
  const x = clamp(input, 0, 1);
  const first = points[0]!;
  const last = points[points.length - 1]!;
  if (x <= first.x) return first.y;
  if (x >= last.x) return last.y;
  let low = 0;
  let high = points.length - 1;
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (points[middle]!.x <= x) low = middle;
    else high = middle;
  }
  const tangents = tangentsOf(points);
  const p0 = points[low]!;
  const p1 = points[high]!;
  const h = p1.x - p0.x;
  const t = (x - p0.x) / h;
  const t2 = t * t;
  const t3 = t2 * t;
  const value =
    (2 * t3 - 3 * t2 + 1) * p0.y + (t3 - 2 * t2 + t) * h * tangents[low]! + (-2 * t3 + 3 * t2) * p1.y + (t3 - t2) * h * tangents[high]!;
  return clamp(value, Math.min(p0.y, p1.y), Math.max(p0.y, p1.y));
}

/** The point nearest to (x, y) within `radius` (curve units), or -1. */
export function pointIndexNear(curve: ToneCurve, x: number, y: number, radius: number): number {
  let best = -1;
  let nearest = Infinity;
  curve.points.forEach((point, index) => {
    const distance = Math.hypot(point.x - x, point.y - y);
    if (distance <= radius && distance < nearest) {
      best = index;
      nearest = distance;
    }
  });
  return best;
}

/** The curve with a new point at input `x` on the curve, and its index; `null` when there are 16 points or `x` is too close to one. */
export function insertingPointAtInput(curve: ToneCurve, x: number): { curve: ToneCurve; index: number } | null {
  if (curve.points.length >= POINT_COUNT.max) return null;
  const at = clamp(x, 0, 1);
  if (curve.points.some((point) => Math.abs(point.x - at) < MINIMUM_POINT_GAP)) return null;
  const y = clamp(valueAt(curve, at), 0, 1);
  const found = curve.points.findIndex((point) => point.x > at);
  const index = found === -1 ? curve.points.length : found;
  const points = [...curve.points];
  points.splice(index, 0, { x: at, y });
  return { curve: { points }, index };
}

/** The curve without point `index`; `null` when only two are left or the index does not exist. */
export function removingPoint(curve: ToneCurve, index: number): ToneCurve | null {
  if (index < 0 || index >= curve.points.length || curve.points.length <= POINT_COUNT.min) return null;
  return { points: curve.points.filter((_, at) => at !== index) };
}

/** The curve with point `index` moved to (x, y): both clamped to 0...1 and the input held between the neighbours. */
export function movingPoint(curve: ToneCurve, index: number, x: number, y: number): ToneCurve | null {
  if (index < 0 || index >= curve.points.length) return null;
  const lower = index > 0 ? curve.points[index - 1]!.x + MINIMUM_POINT_GAP : 0;
  const upper = index < curve.points.length - 1 ? curve.points[index + 1]!.x - MINIMUM_POINT_GAP : 1;
  const points = [...curve.points];
  points[index] = { x: clamp(x, lower, Math.max(upper, lower)), y: clamp(y, 0, 1) };
  return { points };
}

/** The curve with point `index` nudged by (dx, dy), for the arrow keys. */
export function steppingPoint(curve: ToneCurve, index: number, dx: number, dy: number): ToneCurve | null {
  const point = curve.points[index];
  return point ? movingPoint(curve, index, point.x + dx, point.y + dy) : null;
}

/** The SVG path of the curve over a plot of `width` x `height`, y up. */
export function curvePath(curve: ToneCurve, width: number, height: number, samples = 64): string {
  const parts: string[] = [];
  for (let step = 0; step <= samples; step++) {
    const x = step / samples;
    parts.push(`${step === 0 ? "M" : "L"}${(x * width).toFixed(2)} ${((1 - valueAt(curve, x)) * height).toFixed(2)}`);
  }
  return parts.join(" ");
}
