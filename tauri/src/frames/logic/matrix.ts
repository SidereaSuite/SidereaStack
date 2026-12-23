// The drawing rules of the window "Sessions and Calibration" that do not depend on Vue: sizes from `StackingLayout` of the Swift app and
// how a cell looks for its origin.

import type { MessageKey } from "../../i18n";
import type { OriginId } from "../types";

export const MATRIX = {
  sessionColumn: 150,
  lightsColumn: 130,
  cellWidth: 150,
  cellMinWidth: 90,
  cellSidePadding: 12,
  sheetPadding: 16,
  scrollFromColumns: 6,
  rowMinHeight: 72,
  lightLineHeight: 16,
  cellPadding: 8,
} as const;

/** The row grows with the lights it lists (`rowHeight` of the Swift sheet). */
export const rowHeight = (lightCount: number): number => Math.max(MATRIX.rowMinHeight, lightCount * MATRIX.lightLineHeight + MATRIX.cellPadding * 2);

/** The cells scroll sideways from six columns on, and in a sheet too narrow to give each cell its minimum width. */
export function scrolls(columnCount: number, areaWidth: number): boolean {
  const cellsWidth = areaWidth - 2 * MATRIX.sheetPadding - MATRIX.sessionColumn - MATRIX.lightsColumn - 2 * MATRIX.cellSidePadding;
  const tooNarrow = areaWidth > 0 && cellsWidth / Math.max(columnCount, 1) < MATRIX.cellMinWidth;
  return columnCount >= MATRIX.scrollFromColumns || tooNarrow;
}

/** The strength and the dash of a cell's border: the origin is told apart by more than its colour. */
export function borderOf(origin: OriginId): { width: number; dash: string } {
  const strong = origin === "own" || origin === "missing";
  const dash = origin === "missing" ? "4 3" : origin === "withoutFlat" ? "1.5 3" : "";
  return { width: strong ? 2 : 1, dash };
}

/** The key of a cell as the checks name it. */
export const cellKey = (session: string, column: string): string => `${session}|${column}`;

/** Whether the cells of a check are the ones that are marked. */
export function isMarked(marked: ReadonlySet<string>, cells: readonly [string, string][]): boolean {
  return cells.length > 0 && marked.size === cells.length && cells.every(([session, column]) => marked.has(cellKey(session, column)));
}

/** A click on a check marks its cells, a second click takes the mark away. */
export function toggleMark(marked: ReadonlySet<string>, cells: readonly [string, string][]): Set<string> {
  return isMarked(marked, cells) ? new Set() : new Set(cells.map(([session, column]) => cellKey(session, column)));
}

/** The words of the legend, and of an origin in a cell's label. */
export const ORIGIN_TITLE: Record<OriginId, MessageKey> = {
  own: "Only this session",
  shared: "Shared with other sessions",
  allSessions: "All Sessions",
  missing: "Missing",
  noneInProject: "None in project",
  withoutFlat: "Without flat (chosen)",
  notNeeded: "Not needed",
};
