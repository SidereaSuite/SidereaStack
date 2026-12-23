// The parameters of a module as the inspector draws them. The descriptors come from Rust (`stack_core::ParameterDescriptor`, through
// `ModuleInfo` of the module registry); nothing here knows a module by name, so a module that is listed in `builtin_modules()` shows up
// with its controls without UI code. Every kind has a control: numbers, choices, toggles, tone curves, another open image and an imported
// spectral curve (SIDEREA-249).

import type { ToneCurveSet } from "./curves";

export type ParameterScale = "linear" | "logarithmic";

export type ParameterKind =
  | { type: "number"; min: number; max: number; step?: number; scale: ParameterScale }
  | { type: "choice"; options: { id: string; label: string }[] }
  | { type: "toggle" }
  | { type: "image" }
  | { type: "curve"; perChannel?: { parameterId: string; optionId: string } }
  | { type: "spectralCurve" };

/** Points at another open image without holding its pixels (Rust: `ImageReference`). */
export interface ImageReference {
  title: string;
  path?: string;
}

/** A curve over the wavelength, imported from a file: the samples are `[nanometres, value]` (Rust: `ImportedSpectralCurve`). */
export interface ImportedSpectralCurve {
  name: string;
  samples: [number, number][];
}

/** The value of one parameter, as Rust (de)serializes it: `{ number: 0.5 }`, `{ choice: "linked" }`, `{ toggle: true }`, `{ image: null }`,
 * `{ curve: {...} }`, `{ spectralCurve: null }`. */
export type ParameterValue =
  | { number: number }
  | { choice: string }
  | { toggle: boolean }
  | { image: ImageReference | null }
  | { curve: ToneCurveSet }
  | { spectralCurve: ImportedSpectralCurve | null };
export type ParameterValues = Record<string, ParameterValue>;

/** The role of a parameter as a level in the value range: the histogram draws a line for it. */
export type HistogramMarker = "shadows" | "midtones" | "highlights";

export interface ParameterDescriptor {
  id: string;
  label: string;
  kind: ParameterKind;
  default: unknown;
  histogramMarker?: HistogramMarker;
  unit?: "pixels";
  channel?: "red" | "green" | "blue";
  shownWhen?: { parameterId: string; optionId: string };
}

export interface ModuleInfo {
  id: string;
  name: string;
  category: string;
  workflowStep: string;
  icon: string;
  /** The step can run through a mask. */
  supportsMask?: boolean;
  /** The module has a window of its own in the Swift app (Stretch, Curves). */
  hasOwnWindow?: boolean;
  parameters: ParameterDescriptor[];
}

const isValue = (value: unknown): value is ParameterValue =>
  typeof value === "object" &&
  value !== null &&
  ("number" in value || "choice" in value || "toggle" in value || "image" in value || "curve" in value || "spectralCurve" in value);

/** The defaults of all descriptors; a default the inspector cannot hold is left out. */
export function defaultValues(descriptors: readonly ParameterDescriptor[]): ParameterValues {
  const values: ParameterValues = {};
  for (const descriptor of descriptors) if (isValue(descriptor.default)) values[descriptor.id] = descriptor.default;
  return values;
}

/** The module combines the open image with another one: it needs a second open image to run. */
export const needsOtherImage = (module: ModuleInfo): boolean => module.parameters.some((descriptor) => descriptor.kind.type === "image");

/** A parameter that depends on a choice is shown only while that choice has the option. */
export function isShown(descriptor: ParameterDescriptor, values: ParameterValues): boolean {
  const condition = descriptor.shownWhen;
  if (!condition) return true;
  const value = values[condition.parameterId];
  return value !== undefined && "choice" in value && value.choice === condition.optionId;
}

/** Slider position 0...1 of a value; a logarithmic scale needs a positive lower bound. */
export function sliderPosition(value: number, min: number, max: number, scale: ParameterScale): number {
  const clamped = Math.min(Math.max(value, min), max);
  if (max === min) return 0;
  if (scale === "logarithmic" && min > 0) return Math.log(clamped / min) / Math.log(max / min);
  return (clamped - min) / (max - min);
}

/** The value at a slider position; the ends map exactly to the bounds. */
export function valueAtPosition(position: number, min: number, max: number, scale: ParameterScale): number {
  const p = Math.min(Math.max(position, 0), 1);
  if (p === 0) return min;
  if (p === 1) return max;
  if (scale === "logarithmic" && min > 0) return min * Math.pow(max / min, p);
  return min + p * (max - min);
}

/** The number shown in the field: as many decimals as the range needs, no trailing zeros. */
export function formatNumber(value: number, min: number, max: number): string {
  const span = Math.abs(max - min);
  const decimals = span >= 100 ? 0 : span >= 10 ? 1 : span >= 1 ? 2 : 3;
  return value.toFixed(decimals);
}

export function numberOf(values: ParameterValues, descriptor: ParameterDescriptor): number {
  const value = values[descriptor.id];
  return value !== undefined && "number" in value ? value.number : 0;
}

export interface HistogramLine {
  marker: HistogramMarker;
  /** The level in 0...1: the histogram's x position. */
  value: number;
  channel: "red" | "green" | "blue" | null;
}

/** The marker lines of the open module: one per number parameter that names a role, as far as it is shown. */
export function histogramLines(descriptors: readonly ParameterDescriptor[], values: ParameterValues): HistogramLine[] {
  const lines: HistogramLine[] = [];
  for (const descriptor of descriptors) {
    if (!descriptor.histogramMarker || descriptor.kind.type !== "number" || !isShown(descriptor, values)) continue;
    lines.push({ marker: descriptor.histogramMarker, value: numberOf(values, descriptor), channel: descriptor.channel ?? null });
  }
  return lines;
}

/** Whether the curve editor shows one curve per channel: the choice parameter its kind names has the option. */
export function curvePerChannel(descriptor: ParameterDescriptor, values: ParameterValues): boolean {
  if (descriptor.kind.type !== "curve" || !descriptor.kind.perChannel) return false;
  const value = values[descriptor.kind.perChannel.parameterId];
  return value !== undefined && "choice" in value && value.choice === descriptor.kind.perChannel.optionId;
}
