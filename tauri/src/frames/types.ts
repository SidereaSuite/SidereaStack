// The data the Frames step gets from Rust (SIDEREA-257, `src-tauri/src/frames`): one interface per DTO, names as the JSON has them.

export type GroupId = "lights" | "darks" | "flats" | "bias" | "unsorted";
export const GROUPS: readonly GroupId[] = ["lights", "darks", "flats", "bias", "unsorted"];

export interface SidebarSession {
  key: string;
  title: string;
  count: number;
  isExcluded: boolean;
  /** The session id; `null` for All Sessions. */
  id: string | null;
}
export interface SidebarGroup {
  group: GroupId;
  name: string;
  count: number;
}
export interface Sidebar {
  sessions: SidebarSession[];
  groups: SidebarGroup[];
  total: number;
}

export interface FramesSnapshot {
  open: boolean;
  name: string;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  undoName: string | null;
  redoName: string | null;
  undoNames: string[];
  revision: number;
  summary: string;
  total: number;
  missingCount: number;
  hasLights: boolean;
  relinkNote: string | null;
  /** Frames read so far and in all, while an import runs. */
  importing: [number, number] | null;
  sidebar: Sidebar;
  timeZone: string;
  /** The project stacks as a mosaic: the table shows the Tile column (SIDEREA-259). */
  mosaic: boolean;
}

export interface FilterRequest {
  scopes: string[];
  groups: GroupId[];
  tiles: string[];
  only: string[] | null;
}
export type SortKey = "name" | "session" | "captured" | "group" | "filter" | "exposure" | "gain" | "temperature" | "status" | "tile";
export interface SortRequest {
  key: SortKey;
  ascending: boolean;
}
export interface TableRequest {
  filter: FilterRequest;
  sort: SortRequest | null;
}

export type StatusKind = "missing" | "unreadable" | "skipped" | "excludedBySession" | "excluded" | "marked" | "kept" | "warning" | "ok" | "pending";
export interface FrameRow {
  url: string;
  fileName: string;
  group: GroupId;
  groupName: string;
  status: { kind: StatusKind; text: string; help: string };
  session: string;
  time: string | null;
  timeLabel: string | null;
  filter: string | null;
  exposure: string;
  gain: string;
  temperature: string;
  isMissing: boolean;
  dimmed: boolean;
  isExcluded: boolean;
  isMarked: boolean;
  isKept: boolean;
  tile: string | null;
}
export interface TableAnswer {
  count: number;
  summary: { frames: number; sessions: number; marked: number; excluded: number; text: string };
  revision: number;
}

export interface FrameMenu {
  count: number;
  groups: { group: GroupId; name: string; disabled: boolean }[];
  mode: "single" | "several";
  sessions: { id: string; title: string; isCurrent: boolean; isMixed: boolean }[];
  offersAllSessions: boolean;
  allSessionsIsCurrent: boolean;
  canReturnToNight: boolean;
  excludesAll: boolean;
  keepAnyway: string[];
  removeKeep: string[];
  lights: number;
  hasMissingFrames: boolean;
  /** The selected frames whose files exist. */
  existing: string[];
  /** One frame is selected, its file exists and is a FITS or XISF file. */
  canShowHeader: boolean;
  /** The Tile submenu: the project is a mosaic and lights are selected (SIDEREA-259). */
  offersTiles: boolean;
  tiles: { id: string; title: string; isCurrent: boolean }[];
  automaticTileIsCurrent: boolean;
}

export interface SessionNodeMenu {
  id: string;
  title: string;
  name: string;
  canRename: boolean;
  isExcluded: boolean;
  mergeTargets: { id: string; title: string }[];
  canDelete: boolean;
}

export type EditAction =
  | { kind: "move"; urls: string[]; group: GroupId }
  | { kind: "remove"; urls: string[] }
  | { kind: "setExcluded"; urls: string[]; excluded: boolean }
  | { kind: "setKept"; urls: string[]; kept: boolean }
  | { kind: "setTile"; urls: string[]; tile: string | null }
  | { kind: "assignSession"; urls: string[]; scope: string }
  | { kind: "chooseSession"; urls: string[]; session: string }
  | { kind: "useNightOfCapture"; urls: string[] }
  | { kind: "createSession"; name: string; urls: string[] }
  | { kind: "newSession"; name: string }
  | { kind: "renameSession"; id: string; name: string }
  | { kind: "setSessionNotes"; id: string; text: string }
  | { kind: "setSessionExcluded"; id: string; excluded: boolean }
  | { kind: "mergeSession"; id: string; into: string }
  | { kind: "deleteSession"; id: string }
  | { kind: "setTimeZone"; identifier: string }
  | { kind: "matrix"; action: number };

export interface Edited {
  snapshot: FramesSnapshot;
  created: string | null;
}

export type FramesEvent =
  | { kind: "import"; done: number; total: number; running: boolean }
  | { kind: "changed" }
  | { kind: "importFinished"; message: string | null };

// MARK: Sessions and Calibration

export type OriginId = "own" | "shared" | "allSessions" | "missing" | "noneInProject" | "withoutFlat" | "notNeeded";
export const ORIGINS: readonly OriginId[] = ["own", "shared", "allSessions", "missing", "noneInProject", "withoutFlat", "notNeeded"];

export interface Choice {
  title: string;
  detail: string;
  isOn: boolean;
  isUsed: boolean;
  action: number;
}
export interface Popover {
  title: string;
  frames: Choice[];
  assignsFrames: boolean;
  masters: Choice[];
  buildFromFrames: Choice | null;
  withoutFlat: [boolean, number] | null;
  reset: number[];
  isReadOnly: boolean;
  note: string | null;
}
export interface MatrixCell {
  session: string;
  column: string;
  origin: OriginId;
  text: string;
  detail: string;
  mastersText: string;
  mastersDetail: string;
  warns: boolean;
  accessibilityLabel: string;
  mastersAccessibilityLabel: string;
  checks: string[];
  popover: Popover | null;
}
export interface Matrix {
  columns: { id: string; kind: "flat" | "dark" | "bias"; title: string }[];
  rows: { id: string; title: string; subtitle: string | null; isExcluded: boolean; lights: string[]; cells: MatrixCell[] }[];
  checks: { severity: "warning" | "info"; message: string; cells: [string, string][] }[];
  result: string;
  isOneSession: boolean;
  isEmpty: boolean;
}

// MARK: Manage Sessions

export interface SessionRow {
  id: string;
  title: string;
  kind: "night" | "noDate" | "manual";
  lightCount: number;
  meta: string;
  isExcluded: boolean;
  accessibilityLabel: string;
}
export interface CalibrationPart {
  session: string;
  column: string;
  title: string;
  text: string;
  origin: OriginId;
  originText: string;
  warns: boolean;
  accessibilityLabel: string;
}
export interface CalibrationLine {
  filter: string;
  lights: string;
  flat: CalibrationPart;
  darks: CalibrationPart[];
  bias: CalibrationPart | null;
  withoutFlat: [boolean, boolean, number] | null;
}
export interface SessionDetail {
  id: string;
  title: string;
  name: string;
  placeholder: string;
  canRename: boolean;
  night: string;
  notes: string;
  isExcluded: boolean;
  tiles: { id: string; label: string; value: string; hint: string; warns: boolean; accessibilityLabel: string }[];
  calibration: CalibrationLine[];
  calibrationNote: string | null;
  frameSets: { id: string; group: GroupId; title: string; scope: string; isUsed: boolean; urls: string[]; canAssign: boolean; accessibilityLabel: string }[];
  mergeTargets: { id: string; title: string }[];
  canDelete: boolean;
}
export interface Sessions {
  summary: string;
  rows: SessionRow[];
  selected: string | null;
  detail: SessionDetail | null;
  timeZone: string;
  deleteHint: string;
}

// MARK: Masters

export interface MasterRow {
  id: string;
  name: string;
  kind: string;
  kindName: string;
  values: string;
  details: string;
  isUsedByProject: boolean;
  validityText: string;
  validityFrom: string | null;
  validityUntil: string | null;
  validityIsUnlimited: boolean;
  inLibrary: boolean;
}
export interface MastersList {
  count: number;
  sections: { kind: string; title: string; rows: MasterRow[] }[];
}
export interface Library {
  folder: string;
  isDefault: boolean;
  /** Where the library lives while the settings name no folder. */
  defaultFolder: string;
  folderIsMissing: boolean;
  holdsLibrary: boolean;
  masters: MastersList;
}
export interface Validity {
  from: string | null;
  until: string | null;
}
export type Transfer = "move" | "copy" | "none";

// MARK: Preview

export interface Picture {
  width: number;
  height: number;
  /** The size of the frame the picture was made from. */
  frameWidth: number;
  frameHeight: number;
  rgba: Uint8ClampedArray;
}
export interface LoupePicture {
  width: number;
  height: number;
  /** Which pixels of the frame the crop is: origin and size. */
  region: { x: number; y: number; width: number; height: number };
  frameWidth: number;
  frameHeight: number;
  rgba: Uint8ClampedArray;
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

/** What Clear Project takes out (`frames_clear_summary`): the frames per group that has some, the project's own masters and the cache in bytes. */
export interface ClearSummary {
  frames: { name: string; count: number }[];
  masters: number;
  cacheBytes: number;
}
