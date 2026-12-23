// The shapes the Stack step's commands answer with (`src-tauri/src/stack/*.rs`). Texts that come from the core are translated already.

export type Severity = "error" | "warning" | "info";

export interface SettingsDto {
  bayerOverride: string | null;
  reference: string | null;
  lowSigma: number;
  highSigma: number;
  normalizes: boolean;
  makesRejectionMap: boolean;
  correctsCosmetics: boolean;
  addsMastersToLibrary: boolean;
  mirrorsResults: boolean;
  mosaic: boolean;
  savesDiskSpace: boolean;
}

export interface GroupDto {
  group: "lights" | "darks" | "flats" | "bias";
  title: string;
  count: number;
  excluded: number;
}
export interface FilterDto {
  filter: string | null;
  lights: number;
  exposure: string | null;
}
export interface FormatDto {
  colors: "bayer" | "mono" | "rgb";
  pattern: string | null;
  size: string;
}
export interface SummaryDto {
  groups: GroupDto[];
  filters: FilterDto[];
  sessions: number;
  format: FormatDto | null;
  stackedCount: number;
  excludedCount: number;
}
export interface CheckDto {
  severity: Severity;
  message: string;
}
export interface BlockerDto {
  reason: string;
  message: string;
}
export interface MasterRowDto {
  key: string;
  kind: string;
  title: string;
  state: "accepted" | "declined" | "proposed" | "noFit" | "none";
  masterId: string | null;
  masterName: string | null;
  origin: "project" | "library" | null;
  misfit: string | null;
  reasons: string | null;
  details: string | null;
}
export interface BuiltMasterDto {
  key: string;
  title: string;
  placeholder: string | null;
}
export interface CacheDto {
  stacking: number;
  history: number;
  analysis: number;
  total: number;
}
export interface CellDto {
  text: string;
  warns: boolean;
}
export interface SessionRowDto {
  title: string;
  lights: string[];
  flats: CellDto[];
  darks: CellDto[];
  bias: CellDto | null;
}
export interface OverviewDto {
  projectName: string;
  revision: number;
  settings: SettingsDto;
  summary: SummaryDto;
  checks: CheckDto[];
  blocker: BlockerDto | null;
  masters: MasterRowDto[];
  builtMasters: BuiltMasterDto[];
  sessions: SessionRowDto[];
  cache: CacheDto;
  lights: { path: string; name: string }[];
  mastersOnly: boolean;
  variants: number;
  folder: string;
}

export type SettingsEdit =
  | { kind: "bayer"; value: string | null }
  | { kind: "reference"; path: string | null }
  | { kind: "lowSigma"; value: number }
  | { kind: "highSigma"; value: number }
  | { kind: "normalizes"; value: boolean }
  | { kind: "rejectionMap"; value: boolean }
  | { kind: "cosmetics"; value: boolean }
  | { kind: "addsMasters"; value: boolean }
  | { kind: "mirrorsResults"; value: boolean }
  | { kind: "mosaic"; value: boolean }
  | { kind: "savesDiskSpace"; value: boolean }
  | { kind: "acceptMaster"; slot: string; id: string }
  | { kind: "declineMaster"; slot: string }
  | { kind: "resetMaster"; slot: string };

// MARK: Mosaic

export interface TileRowDto {
  id: string;
  title: string;
  name: string | null;
  frames: number;
  exposure: string | null;
  share: number;
  isBest: boolean;
  behind: string | null;
  framesToCatchUp: number | null;
  solve: "notMeasured" | "waiting" | "solving" | "solved" | "failed";
  solveMessage: string | null;
  marked: Severity | null;
}
export interface TileTableDto {
  filter: string | null;
  rows: TileRowDto[];
}
export interface MosaicDto {
  tables: TileTableDto[];
  tileCount: number;
  unplaced: number;
  checks: { severity: Severity; message: string }[];
  blocking: string | null;
  map: { width: number; height: number; outlines: { tile: string; title: string; corners: [number, number][] }[] } | null;
  referenceTile: string | null;
  tilesUnsolved: number;
}
export type MosaicEdit = { kind: "rename"; tile: string; name: string | null } | { kind: "reset" };

// MARK: Run

export type RunPhase = "idle" | "running" | "saving" | "done" | "failed" | "cancelled";

export interface StepRow {
  logName: string;
  title: string | null;
  completed: number;
  total: number;
}
export interface LogLine {
  at: number;
  text: string;
}
export interface ResultInfo {
  path: string;
  name: string;
  title: string;
  filter: string | null;
  frameCount: number;
  variant: string | null;
  mosaic: boolean;
  hasReport: boolean;
}
export interface BuiltInfo {
  title: string;
  frameCount: number;
  savedTo: string | null;
  addedToLibrary: boolean;
}
export interface AlignmentRow {
  path: string;
  name: string;
  stars: number;
  matched: number | null;
  shiftX: number | null;
  shiftY: number | null;
  rotation: number | null;
  scale: number | null;
  status: "detected" | "reference" | "aligned" | "notMatched";
}
export interface SkippedRow {
  path: string;
  name: string;
  reason: string;
}
export interface RunState {
  runId: number;
  phase: RunPhase;
  startedAt: number | null;
  finishedAt: number | null;
  frameCount: number;
  mastersOnly: boolean;
  overall: number;
  currentStep: string | null;
  steps: StepRow[];
  logCount: number;
  alignmentCount: number;
  message: string | null;
  durationSeconds: number | null;
  results: ResultInfo[];
  builtMasters: BuiltInfo[];
  warnings: string[];
  logFile: string | null;
  rejectionMaps: { index: number; filter: string | null; variant: string | null }[];
  projectFolder: string | null;
}
export interface RunDetails {
  state: RunState;
  log: LogLine[];
  alignments: AlignmentRow[];
  reference: string | null;
  skipped: SkippedRow[];
  opened: unknown[];
}

// MARK: Results, variants, queue

export interface ResultDto {
  path: string;
  name: string;
  modified: number;
  size: number;
  variant: string | null;
  hasReport: boolean;
  hasComparison: boolean;
}
export interface StackSnapshot {
  overview: OverviewDto;
  mosaic: MosaicDto | null;
  results: ResultDto[];
}

export interface VariantOption {
  id: string;
  title: string;
  detail: string;
}
export interface VariantCell {
  slot: string;
  sessionTitle: string;
  columnTitle: string;
  projectText: string;
  options: VariantOption[];
  selected: string;
}
export interface VariantSession {
  id: string;
  title: string;
  summary: string;
  isExcludedInProject: boolean;
  chosen: boolean;
}
export interface VariantDto {
  id: string;
  name: string;
  stacks: boolean;
  summary: string;
  cells: VariantCell[];
  notes: string[];
  orphans: number;
  sessions: VariantSession[];
  hasOwnSessions: boolean;
}
/** The variant "Try as Variant…" made and the cell it came from (the slot text of `VariantsDto` cells). */
export interface TriedVariant {
  id: string;
  slot: string;
}
/** The variant a result window shows; the strip offers Use This Variant for it. */
export interface VariantTag {
  id: string;
  name: string;
  adopted: boolean;
  hasOthers: boolean;
}
/** What "Use This Variant" could not take over. */
export interface Adoption {
  unadopted: string[];
  excluded: string[];
  unadoptedSessions: string[];
}
export interface VariantsDto {
  variants: VariantDto[];
  canSplitBySession: boolean;
  isMosaic: boolean;
}
export type VariantEdit =
  | { kind: "add" }
  | { kind: "addPerSession" }
  | { kind: "delete"; id: string }
  | { kind: "rename"; id: string; name: string }
  | { kind: "stacks"; id: string; value: boolean }
  | { kind: "choose"; id: string; slot: string; option: string }
  | { kind: "chooseSession"; id: string; session: string; value: boolean }
  | { kind: "resetSessions"; id: string }
  | { kind: "clearOrphans"; id: string };

export type EntryStatus = "waiting" | "running" | "finished" | "failed" | "cancelled";
export interface QueueEntry {
  id: string;
  name: string;
  folderPath: string;
  status: EntryStatus;
  fraction: number | null;
  stepName: string | null;
  resultPaths: string[];
  message: string | null;
  warnings: string[];
  savedStateOnly: boolean;
}
export interface QueueDto {
  entries: QueueEntry[];
  openCount: number;
  hasFinished: boolean;
  isWorking: boolean;
  isStopping: boolean;
  isBlockedByMainStack: boolean;
  remainingSeconds: number | null;
  statusText: string;
  runningFolder: string | null;
  canStart: boolean;
}

export interface Guard {
  switchRefusal: string | null;
  quitLines: string[];
}

export interface Reading {
  cpuPercent: number | null;
  cpuText: string | null;
  isHigh: boolean;
  cores: number;
  memoryBytes: number | null;
  memoryText: string | null;
  disk: unknown;
  diskText: string | null;
}
