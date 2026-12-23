// The bridge of the Analyze step to Rust (`src-tauri/src/analyze/commands.rs`). A command that fails rejects with a text. The pictures
// come as raw bytes (a few 32-bit numbers, then RGBA), never as JSON.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AnalyzeEvent, Chart, Field, LoupePicture, LoupeRequest, Menu, Metric, Picture, Placed, Row, Stars, Status, TableAnswer, TableRequest } from "./types";

export const status = (): Promise<Status> => invoke("analyze_status");
export const table = (request: TableRequest): Promise<TableAnswer> => invoke("analyze_table", { request });
export const rows = (request: TableRequest, start: number, end: number): Promise<Row[]> => invoke("analyze_rows", { request, start, end });
export const urls = (request: TableRequest): Promise<string[]> => invoke("analyze_urls", { request });
export const menu = (urls: string[], request: TableRequest): Promise<Menu> => invoke("analyze_menu", { urls, request });
export const chart = (request: TableRequest, metric: Metric, plotWidth: number): Promise<Chart> => invoke("analyze_chart", { request, chart: { metric, plotWidth } });
export const beyond = (request: TableRequest, metric: Metric, limit: number): Promise<string[]> => invoke("analyze_beyond", { request, metric, limit });
export const limitStep = (request: TableRequest, metric: Metric, current: number | null, increase: boolean): Promise<number | null> =>
  invoke("analyze_limit_step", { request, metric, current, increase });
export const limitDrag = (metric: Metric, value: number | null, distance: number): Promise<number | null> => invoke("analyze_limit_drag", { metric, value, distance });

export const exclude = (urls: string[], excluded: boolean): Promise<{ changed: number }> => invoke("analyze_exclude", { urls, excluded });
export const keep = (urls: string[], kept: boolean): Promise<{ changed: number }> => invoke("analyze_keep", { urls, kept });
export const excludeMarked = (request: TableRequest): Promise<{ changed: number }> => invoke("analyze_exclude_marked", { request });
export const excludeBeyond = (request: TableRequest, metric: Metric, limit: number): Promise<{ changed: number }> =>
  invoke("analyze_exclude_beyond", { request, metric, limit });
export const setReference = (url: string | null): Promise<void> => invoke("analyze_set_reference", { url });

export const start = (): Promise<void> => invoke("analyze_start");
export const stop = (): Promise<void> => invoke("analyze_stop");
export const resume = (): Promise<void> => invoke("analyze_resume");

const words = (bytes: ArrayBuffer, count: number): number[] => Array.from(new Uint32Array(bytes.slice(0, count * 4)));

/** The preview of a frame: width and height of the picture and of the frame, then RGBA. */
export async function preview(url: string, sharedStretch: boolean): Promise<Picture> {
  const bytes = await invoke<ArrayBuffer>("analyze_preview", { url, sharedStretch });
  const [width, height, frameWidth, frameHeight] = words(bytes, 4);
  return { width, height, frameWidth, frameHeight, rgba: new Uint8ClampedArray(bytes.slice(16)) };
}
/** The thumbnail of a frame for the table. */
export async function thumbnail(url: string): Promise<Picture> {
  const bytes = await invoke<ArrayBuffer>("analyze_thumbnail", { url });
  const [width, height, frameWidth, frameHeight] = words(bytes, 4);
  return { width, height, frameWidth, frameHeight, rgba: new Uint8ClampedArray(bytes.slice(16)) };
}
export const prefetch = (urls: string[]): Promise<void> => invoke("analyze_prefetch", { urls });
export async function loupe(request: LoupeRequest, sharedStretch: boolean): Promise<LoupePicture> {
  const bytes = await invoke<ArrayBuffer>("analyze_loupe", { request, sharedStretch });
  const [width, height, x, y, regionWidth, regionHeight, frameWidth, frameHeight] = words(bytes, 8);
  return { width, height, region: { x, y, width: regionWidth, height: regionHeight }, frameWidth, frameHeight, rgba: new Uint8ClampedArray(bytes.slice(32)) };
}
export const closeLoupe = (): Promise<void> => invoke("analyze_close_loupe");
export const leave = (): Promise<void> => invoke("analyze_leave");
export const stars = (url: string): Promise<Stars> => invoke("analyze_stars", { url });

export const fieldRefresh = (): Promise<Field> => invoke("analyze_field_refresh");
export const field = (): Promise<Field> => invoke("analyze_field");
export const fieldRetry = (focalLength: number | null, pixelSize: number | null): Promise<void> => invoke("analyze_field_retry", { focalLength, pixelSize });
export const fieldCancel = (): Promise<void> => invoke("analyze_field_cancel");
export const labels = (scale: number, width: number, height: number, highlighted: string | null): Promise<Placed[]> =>
  invoke("analyze_labels", { scale, width, height, highlighted });
export const marker = (id: string): Promise<[number, number] | null> => invoke("analyze_marker", { id });

/** What the analysis and the solve do on their own; returns the function that stops listening. */
export const onEvent = (handler: (event: AnalyzeEvent) => void): Promise<UnlistenFn> => listen<AnalyzeEvent>("analyze-event", (event) => handler(event.payload));
