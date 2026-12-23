// The bridge of the Export step to Rust (`src-tauri/src/export_step/commands.rs`). A command that fails rejects with a text.

import { invoke } from "@tauri-apps/api/core";
import type { Conflict, Format, Layout, Options, Overlay, OverlayAnswer, Overview, Plan, Preview, PresetAction, PresetName, ReportLevel, ReportOverview, Written, WrittenReport } from "./types";

export const options = (): Promise<Options> => invoke("export_options");
export const setOptions = (options: Options): Promise<void> => invoke("export_set_options", { options });
export const presetOptions = (name: PresetName): Promise<Options | null> => invoke("export_preset_options", { name });
export const changeFormat = (options: Options, format: Format): Promise<Options> => invoke("export_change_format", { options, format });
export const overview = (options: Options): Promise<Overview> => invoke("export_overview", { options });
export const plan = (options: Options, name: string, folder: string): Promise<Plan> => invoke("export_plan", { options, name, folder });
export const write = (options: Options, name: string, folder: string, conflict: Conflict | null): Promise<Written> =>
  invoke("export_write", { options, name, folder, conflict });

/** The preview of the file: width and height of the picture, then RGBA. */
export async function preview(options: Options): Promise<Preview> {
  const bytes = await invoke<ArrayBuffer>("export_preview", { options });
  const [width, height] = Array.from(new Uint32Array(bytes.slice(0, 8)));
  return { width, height, rgba: new Uint8ClampedArray(bytes.slice(8)) };
}

export const overlayLayout = (): Promise<Layout | null> => invoke("export_overlay_layout");
export const overlay = (): Promise<OverlayAnswer> => invoke("export_overlay");
export const setEnabled = (enabled: boolean): Promise<OverlayAnswer> => invoke("export_overlay_enabled", { enabled });
export const setOverlay = (overlay: Overlay): Promise<OverlayAnswer> => invoke("export_overlay_set", { overlay });
export const logoBlock = (path: string): Promise<Overlay["blocks"][number]> => invoke("export_logo_block", { path });
export const preset = (action: PresetAction): Promise<OverlayAnswer> => invoke("export_preset", { action });

export const reportOverview = (askedFor: string | null): Promise<ReportOverview | null> => invoke("export_report_overview", { askedFor });
export const reportWrite = (result: string, level: ReportLevel, folder: string): Promise<WrittenReport | null> => invoke("export_report_write", { result, level, folder });
