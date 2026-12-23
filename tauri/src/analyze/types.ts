// The data the Analyze step gets from Rust (SIDEREA-259, `src-tauri/src/analyze`): one interface per DTO, names as the JSON has them.

export type Metric = "stars" | "fwhm" | "roundness" | "signal" | "background";
export const METRICS: readonly Metric[] = ["stars", "fwhm", "roundness", "signal", "background"];

export type SortKey = "name" | "status" | "session" | "filter" | "stars" | "fwhm" | "roundness" | "signal" | "background" | "score" | "alignedStars";
export interface SortRequest {
  key: SortKey;
  ascending: boolean;
}
export interface TableRequest {
  /** Only these frames (the review of "Review Selected Frames"); null shows every light. */
  only: string[] | null;
  sort: SortRequest | null;
}

export interface Status {
  revision: number;
  open: boolean;
  name: string;
  hasLights: boolean;
  analyzing: boolean;
  stopped: boolean;
  done: number;
  total: number;
  fraction: number;
  /** "stack" or "queue" while that keeps the analysis from measuring. */
  blockedBy: "stack" | "queue" | null;
  reference: string | null;
  referenceManual: boolean;
  unmeasured: number;
  /** The first light of the kind of each light, whose stretch the lights of that kind share. */
  stretchReferences: Record<string, string>;
}

export interface RowStatus {
  kind: string;
  text: string;
  help: string;
}
export interface Deviation {
  stars: boolean;
  fwhm: boolean;
  roundness: boolean;
  signal: boolean;
  background: boolean;
}
export interface Row {
  url: string;
  fileName: string;
  status: RowStatus;
  session: string;
  filter: string | null;
  stars: string;
  fwhm: string;
  roundness: string;
  signal: string;
  background: string;
  score: string;
  alignedStars: string;
  deviates: Deviation;
  isMissing: boolean;
  dimmed: boolean;
  isExcluded: boolean;
  isMarked: boolean;
  isKept: boolean;
  reference: "manual" | "automatic" | null;
  tile: string | null;
}
export interface TableAnswer {
  count: number;
  summary: { frames: number; sessions: number; marked: number; excluded: number; text: string };
  toExclude: number;
  isReview: boolean;
}

export interface Menu {
  excludesAll: boolean;
  keep: string[];
  unkeep: string[];
  useAsReference: { enabled: boolean; reason: string } | null;
  automaticReference: boolean;
  existing: string[];
}

export interface ChartPoint {
  url: string;
  name: string;
  x: number;
  value: number;
  valueText: string;
  series: number;
  marked: boolean;
  kept: boolean;
  excluded: boolean;
  reference: boolean;
  spoken: string;
}
export interface ChartSegment {
  title: string;
  start: number;
  end: number;
}
export interface ChartLabel {
  x: number;
  time: string;
  date: string | null;
  spoken: string;
  alignment: "leading" | "center" | "trailing";
}
export interface Chart {
  metric: Metric;
  title: string;
  higherIsBetter: boolean;
  axisLength: number;
  yMin: number;
  yMax: number;
  ticks: { value: number; text: string }[];
  points: ChartPoint[];
  segments: ChartSegment[];
  gaps: [number, number][];
  labels: ChartLabel[];
  series: string[];
  undated: number;
  unvalued: number;
  unvaluedText: string | null;
  undatedText: string | null;
  showsCameraClock: boolean;
  summary: string;
}

export interface Stars {
  width: number;
  height: number;
  /** x, y and FWHM of each star in pixels of the frame. */
  stars: [number, number, number][];
}

export interface Picture {
  width: number;
  height: number;
  frameWidth: number;
  frameHeight: number;
  rgba: Uint8ClampedArray<ArrayBuffer>;
}
export interface LoupePicture {
  width: number;
  height: number;
  region: { x: number; y: number; width: number; height: number };
  frameWidth: number;
  frameHeight: number;
  rgba: Uint8ClampedArray<ArrayBuffer>;
}
export interface LoupeRequest {
  url: string;
  x: number;
  y: number;
  zoom: number;
  panel: number;
  mode: "stars" | "preview";
  autoStretch: boolean;
}

export interface ContentRow {
  id: string;
  title: string;
  details: string;
  spoken: string;
  isStar: boolean;
}
export interface SkyObject {
  id: string;
  shape: "ellipse" | "cross";
  x: number;
  y: number;
  semiMajor: number;
  semiMinor: number;
  angle: number;
}
export interface Solved {
  width: number;
  height: number;
  center: string;
  constellation: string | null;
  fieldSize: string;
  rotation: string;
  pixelScale: string;
  solution: string;
  rows: ContentRow[];
  objects: SkyObject[];
  stars: { id: string; x: number; y: number }[];
}
export interface Field {
  state: "idle" | "solving" | "solved" | "failed";
  idle: "noReference" | "notMeasured" | "waitingForAnalysis" | "noProject" | null;
  fraction: number;
  reference: string | null;
  referenceName: string | null;
  failure: { cancelled: boolean; message: string; hint: string | null } | null;
  focalLength: number | null;
  pixelSize: number | null;
  solved: Solved | null;
}
export interface Placed {
  id: string;
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export type AnalyzeEvent =
  | { kind: "progress"; running: boolean; done: number; total: number }
  | { kind: "changed" }
  | { kind: "finished" }
  | { kind: "field" };
