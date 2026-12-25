// The mask of a step and the brush of the painted mask (SIDEREA-165, 167; Swift: `MaskControl`, `StepMask`, `PaintBrush`). The session
// core (`stack-session`) does the painting and the masked run; this holds what the window sends and how it reads a pointer.

import { msg, type MessageKey } from "../i18n";

export type MaskKind = "none" | "stars" | "outsideStars" | "painted" | "outsidePainted";

/** The kinds with the key of their name in the catalog (the Swift keys `mask.<kind>`). */
export const MASK_KINDS: readonly { kind: MaskKind; label: MessageKey }[] = [
  { kind: "none", label: msg("mask.none") },
  { kind: "stars", label: msg("mask.stars") },
  { kind: "outsideStars", label: msg("mask.outsideStars") },
  { kind: "painted", label: msg("mask.painted") },
  { kind: "outsidePainted", label: msg("mask.outsidePainted") },
];

/** What the window holds for the mask of the open module. */
export interface MaskChoice {
  kind: MaskKind;
  /** Extra pixels on the radius of every star disc (star kinds only). */
  growth: number;
  /** Softness of the mask edge (star kinds only): 0 is a hard edge, 1 a wide ramp. */
  softness: number;
}

export const GROWTH_RANGE = { min: 0, max: 20 };
export const SOFTNESS_RANGE = { min: 0, max: 1 };
export const NO_MASK: MaskChoice = { kind: "none", growth: 2, softness: 0.5 };

export const usesStars = (kind: MaskKind): boolean => kind === "stars" || kind === "outsideStars";
export const isPainted = (kind: MaskKind): boolean => kind === "painted" || kind === "outsidePainted";
export const isActive = (kind: MaskKind): boolean => kind !== "none";

/** The step mask as `stack_core::StepMask` reads it: growth and softness only count for the star kinds. */
export function stepMaskPayload(choice: MaskChoice): { kind: MaskKind; growth?: number; softness?: number } {
  if (!usesStars(choice.kind)) return { kind: choice.kind };
  return {
    kind: choice.kind,
    growth: Math.min(Math.max(choice.growth, GROWTH_RANGE.min), GROWTH_RANGE.max),
    softness: Math.min(Math.max(choice.softness, SOFTNESS_RANGE.min), SOFTNESS_RANGE.max),
  };
}

/** The mask overlay shows the painted mask for the painted kinds and as a painting aid for every other kind; the step works outside the
 * painted part only for `outsidePainted`. */
export const overlayWorksOutside = (kind: MaskKind): boolean => kind === "outsidePainted";

/** The tint of the mask overlay: the `--mask-tint` token (`styles/icons.css`, the one place of the value) at half opacity, the same in
 * every appearance (the image area is dark). `value` is the token as the style sheet gives it: `#rrggbb` or `#rgb`; anything else tints black. */
export function maskTint(value: string): { red: number; green: number; blue: number; opacity: number } {
  const hex = value.trim().replace(/^#/, "");
  const full = hex.length === 3 ? [...hex].map((digit) => digit + digit).join("") : hex;
  const [red, green, blue] = /^[0-9a-f]{6}$/i.test(full) ? [0, 2, 4].map((at) => parseInt(full.slice(at, at + 2), 16) / 255) : [0, 0, 0];
  return { red, green, blue, opacity: 0.5 };
}

export type BrushMode = "paint" | "erase";

/** The brush as the window shows it: the hardness is what a person thinks of, the core takes its inverse as softness. */
export interface Brush {
  mode: BrushMode;
  /** Diameter in image pixels. */
  size: number;
  /** 0...1: 1 is a hard edge. */
  hardness: number;
  /** 0.01...1: how far one stroke can take a pixel towards 1 (paint) or 0 (erase). */
  opacity: number;
}

export const BRUSH_SIZE = { min: 1, max: 1000 };
export const BRUSH_OPACITY = { min: 0.01, max: 1 };
export const DEFAULT_BRUSH: Brush = { mode: "paint", size: 80, hardness: 0.5, opacity: 1 };

const clamp = (value: number, low: number, high: number): number => Math.min(Math.max(Number.isFinite(value) ? value : low, low), high);

export function clampBrush(brush: Brush): Brush {
  return {
    mode: brush.mode,
    size: clamp(Math.round(brush.size), BRUSH_SIZE.min, BRUSH_SIZE.max),
    hardness: clamp(brush.hardness, 0, 1),
    opacity: clamp(brush.opacity, BRUSH_OPACITY.min, BRUSH_OPACITY.max),
  };
}

/** The brush as `BrushDto` of the Rust side reads it. */
export function brushPayload(brush: Brush): { mode: BrushMode; size: number; softness: number; opacity: number } {
  const clamped = clampBrush(brush);
  return { mode: clamped.mode, size: clamped.size, softness: 1 - clamped.hardness, opacity: clamped.opacity };
}

/** The brush circle on screen: its diameter in CSS pixels at the current zoom (`scale` is device pixels per image pixel). */
export const brushCursorSize = (brush: Brush, scale: number, dpr: number): number => (brush.size * scale) / dpr;
