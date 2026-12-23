// The image windows on the dark surface (SIDEREA-248). Every rule of the arrangement (placement, tile, cascade, minimum sizes, desktops) is
// in Rust (`stack-session`); the window only draws what `canvas_state` answers and turns pointer movements into the frames it asks for.
// What is here is arithmetic of the pointer and of the title: which edge a drag grabs, the frame a drag of an edge makes, the title text.

import { t } from "../i18n";
import type { Size, View } from "./viewport";

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type WindowMode = "normal" | "rolledUp" | "maximized";

/** One window of a desktop as Rust answers it. */
export interface CanvasWindowDto {
  id: string;
  frame: Rect;
  state: WindowMode;
  isMinimized: boolean;
  /** Where the window is drawn: the frame, or the whole surface when maximized, or the title bar when rolled up. */
  display: Rect;
}

export interface LayoutDto {
  windows: CanvasWindowDto[];
  /** The window the tools work on; `null` on an empty desktop. */
  activeId: string | null;
}

export interface CanvasDto {
  desktops: LayoutDto[];
  activeIndex: number;
  names: string[];
  /** "Desktop 1" and "1 · Lights": the name of a desktop for the tiles and the menus. */
  titles: string[];
  labels: string[];
  /** Where the windows of a desktop go when it is removed unless the user picks another place; `null` when it cannot be removed. */
  removalTargets: (number | null)[];
  /** The width in points each desktop name gets in the switcher. */
  nameWidth: number;
  canAdd: boolean;
  canRemove: boolean;
  limits: { titleBarHeight: number; minimumWidth: number; minimumHeight: number };
  surface: { width: number; height: number };
}

export const EMPTY_CANVAS: CanvasDto = {
  desktops: [{ windows: [], activeId: null }],
  activeIndex: 0,
  names: [""],
  titles: ["Desktop 1"],
  labels: ["Desktop 1"],
  removalTargets: [null],
  nameWidth: 180,
  canAdd: true,
  canRemove: false,
  limits: { titleBarHeight: 32, minimumWidth: 200, minimumHeight: 120 },
  surface: { width: 0, height: 0 },
};

export const activeLayout = (canvas: CanvasDto): LayoutDto => canvas.desktops[canvas.activeIndex] ?? { windows: [], activeId: null };
export const visibleWindows = (layout: LayoutDto): CanvasWindowDto[] => layout.windows.filter((window) => !window.isMinimized);
export const minimizedWindows = (layout: LayoutDto): CanvasWindowDto[] => layout.windows.filter((window) => window.isMinimized);

/** The desktop a window is on, or -1. */
export function desktopOf(canvas: CanvasDto, id: string): number {
  return canvas.desktops.findIndex((layout) => layout.windows.some((window) => window.id === id));
}

/** Whether a desktop holds a window (the dot of its tile). */
export const hasWindows = (layout: LayoutDto): boolean => layout.windows.length > 0;

// MARK: Dragging the edges

/** The eight strips and corners of a window frame that resize it. */
export type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";

/**
 * The frame after the pointer moved by (dx, dy) while it holds `edge` of `start`. The size never goes below the minimum, and the edge
 * opposite to the one held stays where it is (a left edge dragged past the minimum width does not push the window along).
 */
export function resizedFrame(start: Rect, edge: Edge, dx: number, dy: number, minimum: Size): Rect {
  let { x, y, width, height } = start;
  if (edge.includes("e")) width = Math.max(minimum.w, start.width + dx);
  if (edge.includes("s")) height = Math.max(minimum.h, start.height + dy);
  if (edge.includes("w")) {
    width = Math.max(minimum.w, start.width - dx);
    x = start.x + start.width - width;
  }
  if (edge.includes("n")) {
    height = Math.max(minimum.h, start.height - dy);
    y = start.y + start.height - height;
  }
  return { x, y, width, height };
}

/** The cursor of a resize strip. */
export const EDGE_CURSOR: Record<Edge, string> = {
  n: "ns-resize",
  s: "ns-resize",
  e: "ew-resize",
  w: "ew-resize",
  ne: "nesw-resize",
  sw: "nesw-resize",
  nw: "nwse-resize",
  se: "nwse-resize",
};

// MARK: Titles

/** "Orion.fits · Fit · 37 %" for the title bar of a window: the file, whether the view is the Fit view, and the zoom. */
export function windowTitle(name: string, fitted: boolean, zoomPercent: string): string {
  return `${name} · ${fitted ? t("Fit · %@", zoomPercent) : zoomPercent}`;
}

// MARK: The view of a window as the session file keeps it

/** What the session file keeps of a view: the zoom, whether it is Fit, and the image point in the middle of the area (0...1). */
export interface ViewState {
  magnification: number;
  isFit: boolean;
  centerX: number;
  centerY: number;
}

/** The view of a window as the session file keeps it. */
export function viewStateOf(view: View, box: Size, image: Size, dpr: number, fitted: boolean): ViewState {
  const centerX = (((box.w / 2 - view.x) * dpr) / view.scale) / image.w;
  const centerY = (((box.h / 2 - view.y) * dpr) / view.scale) / image.h;
  return { magnification: view.scale, isFit: fitted, centerX, centerY };
}

/** The view that shows what a saved view state shows in an area of this size. */
export function viewFromState(saved: ViewState, box: Size, image: Size, dpr: number): View {
  return {
    scale: saved.magnification,
    x: box.w / 2 - (saved.centerX * image.w * saved.magnification) / dpr,
    y: box.h / 2 - (saved.centerY * image.h * saved.magnification) / dpr,
  };
}
