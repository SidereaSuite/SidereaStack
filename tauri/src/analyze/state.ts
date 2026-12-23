// The state of the Analyze step (SIDEREA-259). Rust measures, keeps the project and answers what the window asks for; this holds what the
// window itself decides: the table's question, the selection, the chart's metric and limit line, and what the preview shows.

import { reactive } from "vue";
import * as api from "./api";
import { errorText } from "../api";
import { t } from "../i18n";
import { NO_SELECTION, click, contextClick, move, ordered, prune, selectAll, type Modifiers, type Selection } from "../frames/logic/selection";
import { reviewRequest, toggleSort } from "./logic/review";
import { movedLoupe } from "../frames/logic/loupe";
import { SPEED, clampSpeed, nextFrame, playbackInterval, playbackTarget, type TransportAction } from "./logic/transport";
import type { AnalyzeEvent, Chart, Field, Menu, Metric, Row, SortKey, Stars, Status, TableAnswer, TableRequest } from "./types";

const CLOSED: Status = {
  revision: 0, open: false, name: "", hasLights: false, analyzing: false, stopped: false, done: 0, total: 0, fraction: 0, blockedBy: null,
  reference: null, referenceManual: false, unmeasured: 0, stretchReferences: {},
};

function stored<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
  try {
    const value = localStorage.getItem(key);
    return allowed.find((entry) => entry === value) ?? fallback;
  } catch {
    return fallback;
  }
}
export const METRIC_CHOICES: readonly Metric[] = ["stars", "fwhm", "roundness", "signal", "background"];

export const analyze = reactive({
  status: CLOSED as Status,
  request: { only: null, sort: null } as TableRequest,
  table: null as TableAnswer | null,
  rows: [] as Row[],
  /** The urls of the table in its order, for ranges, select all and the arrow keys. */
  urls: [] as string[],
  selection: NO_SELECTION as Selection,
  metric: stored("analyzeMetric", METRIC_CHOICES, "fwhm") as Metric,
  chart: null as Chart | null,
  /** The limit line of the chart: frames beyond it are offered for exclusion. */
  limit: null as number | null,
  beyond: [] as string[],
  plotWidth: 600,
  sharedStretch: true,
  showStars: true,
  showObjects: false,
  /** The playback of the transport, its speed in frames per second, and whether it (and the step keys) pass over the excluded frames. */
  playing: false,
  speed: SPEED.initial as number,
  skipExcluded: false,
  /** The person chose "Show Objects" themselves; the first solve turns it on once, unless this is set. */
  touchedObjects: false,
  stars: null as Stars | null,
  /** The object of the image content the pointer or the keyboard is on, drawn emphasised in the preview. */
  highlighted: null as string | null,
  field: null as Field | null,
  message: null as string | null,
  announcement: "",
  /** The preview shows a frame, so a loupe can magnify it; the preview sets it. */
  loupeAvailable: false,
  /** Where the loupe stands on the frame (0...1 each way), `null` without a loupe; the preview draws it and asks Rust for its picture. */
  loupe: null as { x: number; y: number } | null,
  /** The region of the frame the loupe shows, to step it by a quarter of that; the preview sets it with every picture. */
  loupeRegion: null as { region: { x: number; y: number; width: number; height: number }; frameWidth: number; frameHeight: number } | null,
});

let project: string | null = null;
let listening = false;
let refreshTimer: number | undefined;
let refreshing = false;
let again = false;

const fail = (error: unknown): void => {
  analyze.message = errorText(error);
};

/** Another project is another set of measurements: what the window knew goes. */
export function adoptProject(path: string | null): void {
  if (path === project) return;
  project = path;
  analyze.status = CLOSED;
  analyze.request = { only: null, sort: null };
  analyze.table = null;
  analyze.rows = [];
  analyze.urls = [];
  analyze.selection = NO_SELECTION;
  analyze.chart = null;
  analyze.limit = null;
  analyze.beyond = [];
  analyze.field = null;
  analyze.stars = null;
  analyze.message = null;
  setPlaying(false);
}

function onEvent(event: AnalyzeEvent): void {
  switch (event.kind) {
    case "progress":
      analyze.status = { ...analyze.status, analyzing: event.running, done: event.done, total: event.total, fraction: event.total > 0 ? event.done / event.total : 0 };
      break;
    case "changed":
      scheduleRefresh();
      break;
    case "finished":
      analyze.announcement = t("Analysis finished.");
      scheduleRefresh();
      void refreshField();
      break;
    case "field":
      void api.field().then((field) => applyField(field)).catch(fail);
      break;
  }
}

/** Starts listening and the analysis of the lights that have no measurement yet. */
export async function startAnalyze(): Promise<void> {
  if (!listening) {
    listening = true;
    await api.onEvent(onEvent);
  }
  await refresh();
  await api.start().catch(fail);
  await refresh();
  void refreshField();
}

/** Measurements arrive one by one: the table and the chart ask again after a short rest, not for each one. */
export function scheduleRefresh(): void {
  window.clearTimeout(refreshTimer);
  refreshTimer = window.setTimeout(() => void refresh(), 150);
}

export async function refresh(): Promise<void> {
  if (refreshing) {
    again = true;
    return;
  }
  refreshing = true;
  try {
    const status = await api.status();
    analyze.status = status;
    if (!status.open) return;
    const request = analyze.request;
    const table = await api.table(request);
    const [rows, urls] = await Promise.all([api.rows(request, 0, table.count), api.urls(request)]);
    analyze.table = table;
    analyze.rows = rows;
    analyze.urls = urls;
    analyze.selection = prune(analyze.selection, urls);
    await refreshChart();
  } catch (error) {
    fail(error);
  } finally {
    refreshing = false;
    if (again) {
      again = false;
      void refresh();
    }
  }
}

export async function refreshChart(): Promise<void> {
  if (!analyze.status.open) return;
  analyze.chart = await api.chart(analyze.request, analyze.metric, analyze.plotWidth);
  await refreshBeyond();
}

async function refreshBeyond(): Promise<void> {
  analyze.beyond = analyze.limit === null ? [] : await api.beyond(analyze.request, analyze.metric, analyze.limit);
}

export function setPlotWidth(width: number): void {
  const next = Math.round(width);
  if (next < 100 || next === analyze.plotWidth) return;
  analyze.plotWidth = next;
  void refreshChart().catch(fail);
}

export async function chooseMetric(metric: Metric): Promise<void> {
  analyze.metric = metric;
  analyze.limit = null;
  try {
    localStorage.setItem("analyzeMetric", metric);
  } catch {
    // The choice is only not remembered.
  }
  await refreshChart().catch(fail);
}

export async function setLimit(limit: number | null): Promise<void> {
  analyze.limit = limit;
  await refreshBeyond().catch(fail);
}

export async function stepLimit(increase: boolean): Promise<void> {
  try {
    await setLimit(await api.limitStep(analyze.request, analyze.metric, analyze.limit, increase));
  } catch (error) {
    fail(error);
  }
}

/** Leaves the frames beyond the limit line out of the stack; the line goes. */
export async function excludeBeyond(): Promise<void> {
  if (analyze.limit === null) return;
  try {
    const { changed } = await api.excludeBeyond(analyze.request, analyze.metric, analyze.limit);
    analyze.limit = null;
    analyze.announcement = t("Left out of the stack: %lld", changed);
    await refresh();
  } catch (error) {
    fail(error);
  }
}

// MARK: Table

export function sortBy(key: SortKey): void {
  analyze.request = { ...analyze.request, sort: toggleSort(analyze.request.sort, key) };
  void refresh();
}

/** Shows only these frames (Review Selected Frames of the Frames step). */
export function reviewFrames(urls: readonly string[]): void {
  analyze.request = reviewRequest(analyze.request, urls);
  analyze.selection = NO_SELECTION;
  void refresh();
}

export function showAll(): void {
  reviewFrames([]);
}

export const selectedUrls = (): string[] => ordered(analyze.selection, analyze.urls);
export function selectRow(index: number, modifiers: Modifiers): void {
  analyze.selection = click(analyze.selection, index, analyze.urls, modifiers);
}
export function contextRow(index: number): void {
  analyze.selection = contextClick(analyze.selection, index, analyze.urls);
}
export function moveSelection(delta: number, extend: boolean): void {
  analyze.selection = move(analyze.selection, delta, analyze.urls, extend);
}
export function selectEverything(): void {
  analyze.selection = selectAll(analyze.urls);
}
/** The selection a marquee or a click on the chart makes (the table shows the same frames selected). */
export function selectUrls(urls: readonly string[]): void {
  const set = new Set(urls);
  const indexes = analyze.urls.map((url, index) => (set.has(url) ? index : -1)).filter((index) => index >= 0);
  analyze.selection = { urls: set, anchor: indexes[0] ?? null, focus: indexes[indexes.length - 1] ?? null };
}

export const rowOf = (url: string): Row | undefined => analyze.rows.find((row) => row.url === url);

// MARK: Transport

let playTimer: number | undefined;

/** The frame the transport works from: the one the keyboard is on in the selection, else the first selected (Swift: `AnalyzeModel.shown`). */
export function shownUrl(): string | null {
  const { urls, focus } = analyze.selection;
  const focused = focus === null ? undefined : analyze.urls[focus];
  if (focused !== undefined && urls.has(focused)) return focused;
  return analyze.urls.find((url) => urls.has(url)) ?? null;
}

/** Shows the next (1) or previous (−1) frame of the table, wrapping around; Skip excluded passes over the excluded ones. */
export function stepFrame(delta: number): void {
  const next = nextFrame(shownUrl(), delta, analyze.rows, analyze.skipExcluded);
  if (next !== null) selectUrls([next]);
}

function tick(): void {
  const target = playbackTarget(shownUrl(), analyze.rows, analyze.skipExcluded);
  if (target === null) {
    setPlaying(false);
    return;
  }
  selectUrls([target]);
  playTimer = window.setTimeout(tick, playbackInterval(analyze.speed));
}

export function setPlaying(on: boolean): void {
  window.clearTimeout(playTimer);
  playTimer = undefined;
  analyze.playing = on;
  if (on) playTimer = window.setTimeout(tick, playbackInterval(analyze.speed));
}

export function setSpeed(fps: number): void {
  analyze.speed = clampSpeed(fps);
  // A running playback takes the new speed from the next frame on.
  if (analyze.playing) setPlaying(true);
}

export const togglePlaying = (): void => setPlaying(!analyze.playing);

/** Leaves the shown frame out of the stack or takes it back (one frame, like Swift's X; the table's menu acts on the whole selection). */
export function toggleExcludeShown(): Promise<void> {
  const url = shownUrl();
  const row = url === null ? undefined : rowOf(url);
  return row ? setExcluded([row.url], !row.isExcluded) : Promise.resolve();
}

/** What a key of the step or a button of the transport does. */
export function runTransport(action: TransportAction): void {
  if (action === "previous") stepFrame(-1);
  else if (action === "next") stepFrame(1);
  else if (action === "togglePlay") togglePlaying();
  else void toggleExcludeShown();
}

// MARK: The loupe (View → Loupe at Center, Move Loupe)

/** The loupe opens in the middle of the frame, or goes back there. */
export function centerLoupe(): void {
  if (analyze.loupeAvailable) analyze.loupe = { x: 0.5, y: 0.5 };
}

/** One step of the loupe: `columns` to the right and `rows` down, each a quarter of the region it shows. Nothing without a loupe. */
export function moveLoupe(columns: number, rows: number): void {
  const at = analyze.loupe;
  const shown = analyze.loupeRegion;
  if (!at || !shown) return;
  analyze.loupe = movedLoupe(at, columns, rows, shown.region, shown.frameWidth, shown.frameHeight);
}

// MARK: Edits

async function edited(action: Promise<unknown>): Promise<void> {
  try {
    await action;
    await refresh();
  } catch (error) {
    fail(error);
  }
}

export const setExcluded = (urls: string[], excluded: boolean): Promise<void> => edited(api.exclude(urls, excluded));
export const setKept = (urls: string[], kept: boolean): Promise<void> => edited(api.keep(urls, kept));
export const setReference = (url: string | null): Promise<void> => edited(api.setReference(url));
export async function excludeMarked(): Promise<void> {
  try {
    const { changed } = await api.excludeMarked(analyze.request);
    analyze.announcement = t("Left out of the stack: %lld", changed);
    await refresh();
  } catch (error) {
    fail(error);
  }
}

export const menuFor = (urls: string[]): Promise<Menu | null> => api.menu(urls, analyze.request).catch((error) => (fail(error), null));

// MARK: Analysis

export const stopAnalysis = (): Promise<void> => api.stop().catch(fail).then(() => refresh());
export const resumeAnalysis = (): Promise<void> => api.resume().catch(fail).then(() => refresh());

// MARK: Field of the reference frame

function applyField(field: Field): void {
  const wasSolved = analyze.field?.state === "solved";
  analyze.field = field;
  // "Show Objects" turns itself on once, with the first solve, unless the person has chosen already.
  if (field.state === "solved" && !wasSolved && !analyze.touchedObjects) analyze.showObjects = true;
}

export async function refreshField(): Promise<void> {
  try {
    applyField(await api.fieldRefresh());
  } catch (error) {
    fail(error);
  }
}

export function setShowObjects(on: boolean): void {
  analyze.touchedObjects = true;
  analyze.showObjects = on;
}

export const retryField = (focalLength: number | null, pixelSize: number | null): Promise<void> => api.fieldRetry(focalLength, pixelSize).catch(fail);
export const cancelField = (): Promise<void> => api.fieldCancel().catch(fail);

export async function loadStars(url: string | null): Promise<void> {
  if (!url) {
    analyze.stars = null;
    return;
  }
  try {
    analyze.stars = await api.stars(url);
  } catch (error) {
    fail(error);
  }
}

/** The step is left: the big pictures go, the analysis goes on. */
export function leaveAnalyze(): void {
  setPlaying(false);
  void api.leave().catch(() => undefined);
}
