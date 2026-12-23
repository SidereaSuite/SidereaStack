// The data the Export step gets from Rust (SIDEREA-259, `src-tauri/src/export_step`): one interface per DTO, names as the JSON has them.

export type Format = "fits32" | "xisf32" | "tiff32" | "tiff16" | "png16" | "jpeg8";
export const FORMATS: readonly Format[] = ["fits32", "xisf32", "tiff32", "tiff16", "png16", "jpeg8"];
export type PresetName = "share" | "archive" | "print";

export interface Options {
  format: Format;
  /** The display stretch is baked in; off writes the linear data. */
  asDisplayed: boolean;
  /** The longer side in pixels; null keeps the size. */
  longEdge: number | null;
  jpegQuality: number;
}

export interface Overview {
  hasImage: boolean;
  defaultName: string;
  width: number;
  height: number;
  channels: number;
  outWidth: number;
  outHeight: number;
  bytes: number;
  isExact: boolean;
  supportsOverlay: boolean;
  preset: PresetName | null;
  isLossy: boolean;
  isMosaic: boolean;
}

export interface Plan {
  path: string;
  fileName: string;
  exists: boolean;
}
export type Conflict = "keepBoth" | "replace";
export type Written = { kind: "done"; path: string } | { kind: "exists"; path: string };

export type Anchor = "topLeading" | "top" | "topTrailing" | "leading" | "center" | "trailing" | "bottomLeading" | "bottom" | "bottomTrailing";
export const ANCHORS: readonly Anchor[] = ["topLeading", "top", "topTrailing", "leading", "center", "trailing", "bottomLeading", "bottom", "bottomTrailing"];

export interface Color {
  red: number;
  green: number;
  blue: number;
  alpha: number;
}
export interface Placement {
  anchor: Anchor;
  reference: "image" | "canvas";
  marginX: number;
  marginY: number;
  size: number;
}
export interface TextContent {
  text: string;
  fontFamily: string;
  fontStyle: string;
  color: Color;
  lineSpacing: number;
  alignment: "leading" | "center" | "trailing";
  shadow?: { offsetX: number; offsetY: number; blur: number; color: Color };
  outline?: { width: number; color: Color };
}
export interface LogoContent {
  aspectRatio: number;
  opacity: number;
  tint?: Color;
  /** The size of the embedded picture; the picture itself stays in Rust. */
  imageBytes?: number;
}
export interface Block {
  id: string;
  placement: Placement;
  content: { text: { _0: TextContent } } | { logo: { _0: LogoContent } };
}
export interface Border {
  color: Color;
  top: number;
  leading: number;
  bottom: number;
  trailing: number;
}
export interface Overlay {
  version: number;
  border?: Border;
  blocks: Block[];
}

export interface PresetInfo {
  id: string;
  name: string;
  isBundled: boolean;
}
export interface OverlayAnswer {
  enabled: boolean;
  overlay: Overlay;
  presetId: string | null;
  isModified: boolean;
  presets: PresetInfo[];
  skipped: string[];
  placeholders: { token: string; value: string; name: string }[];
  font: string;
}

export type PresetAction =
  | { action: "apply"; id: string }
  | { action: "detach" }
  | { action: "save"; name: string }
  | { action: "update" }
  | { action: "rename"; id: string; name: string }
  | { action: "delete"; id: string }
  | { action: "duplicate"; id: string }
  | { action: "import"; path: string }
  | { action: "export"; id: string; path: string };

export interface ReportOverview {
  results: { path: string; name: string; hasReport: boolean }[];
  chosen: string | null;
}
export type ReportLevel = "overview" | "detailed";
export interface WrittenReport {
  pdf: string;
  csv: string;
}

export interface Preview {
  width: number;
  height: number;
  rgba: Uint8ClampedArray<ArrayBuffer>;
}

/** Where the blocks of the overlay lie on the picture of the last preview, in that picture's pixels. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
export interface Layout {
  canvasWidth: number;
  canvasHeight: number;
  image: Rect;
  frames: ({ id: string } & Rect)[];
}
