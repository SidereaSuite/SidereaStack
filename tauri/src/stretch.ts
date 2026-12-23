// The commands the Stretch panel reads the open image through (SIDEREA-272; Rust: `stretch_window.rs`). The slider math is in
// `logic/stretchControls.ts`, the geometry of the plots in `logic/stretchPlot.ts`; this is only the wire.

import { invoke } from "@tauri-apps/api/core";
import type { ParameterValues } from "./logic/parameters";
import type { ChannelExtremes, ClipLevels } from "./logic/stretchControls";
import type { ClippingCount } from "./logic/stretchPlot";

/** Which histogram a plot shows: the image, the image in 65 536 bins (for zooming into the shadows), the result of the live preview. */
export type PlotSource = "input" | "fine" | "output";

export interface PlotRequest {
  source: PlotSource;
  columns: number;
  log: boolean;
  /** The part of the value range the columns cover, as fractions of 0...1. */
  start: number;
  end: number;
  /** Which channels of the image to return, in this order. */
  channels: number[];
}

/** The size of the image the steps have made so far: `DocumentDto` has the size of the file, which a Crop or a Resample changes. */
export const currentImageSize = (): Promise<{ width: number; height: number } | null> => invoke("current_image_size");

/** Minimum and maximum of every channel of the open image, for Autozero; null without an image. */
export const stretchExtremes = (): Promise<ChannelExtremes[] | null> => invoke("stretch_extremes");

/** A level below every value: JSON has no infinity, and the core compares with `<`. */
const NOTHING_BELOW = -1e30;

/** How many values of every channel the levels clip. */
export const stretchClipping = (levels: readonly ClipLevels[]): Promise<ClippingCount[]> =>
  invoke("stretch_clipping", { levels: levels.map((level) => ({ low: Number.isFinite(level.low) ? level.low : NOTHING_BELOW, high: level.high })) });

/** The columns of one plot, one list per channel asked for; null while that histogram does not exist (no image, no live preview). */
export const stretchHistogram = (request: PlotRequest): Promise<{ channels: number[][] } | null> => invoke("stretch_histogram", { request });

/** The module's transfer curve over `start`...`end` in `points` samples, null for a module without one. */
export const stretchCurve = (moduleId: string, parameters: ParameterValues, channel: number, points: number, start: number, end: number): Promise<number[] | null> =>
  invoke("stretch_curve", { moduleId, parameters, channel, points, start, end });
