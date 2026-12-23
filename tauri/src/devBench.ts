// Development builds only: the measurement of PERFORMANCE.md. Started with `SIDEREA_NEXT_BENCH=<file> pnpm tauri dev`, the window opens
// that file, runs scripted zoom and pan steps, writes what each took to the log of the app (lines `[bench] ...`, next to the ones of
// Rust) and quits. Every step is one tile of the visible part: the request, the transfer from Rust, the drawing on the canvas and
// the next painted frame.

import * as api from "./api";
import { renderRequest } from "./logic/viewport";
import {
  activateWindow, applySelected, cascadeWindows, dragWindowTo, fit, openFile, panTo, redo, selectModule, setValue, showActualSize, state, tileWindows,
  toggleMaximize, undo, viewControl, zoomBy, type TileTiming,
} from "./state";

const log = (line: string): Promise<void> => api.benchLog(line);
// The pause goes through Rust: a window behind other windows is not drawn and its web view stops the timers (`bench_sleep`).
const pause = (ms: number): Promise<void> => api.benchSleep(ms);
const nextFrame = (): Promise<void> =>
  Promise.race([pause(100), new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))]);

interface Step {
  group: string;
  timing: TileTiming;
  total: number;
}
const steps: Step[] = [];

/** Draws the tile of the current view and records it under `group`. */
async function measure(group: string): Promise<void> {
  const render = viewControl.renderNow;
  if (!render) throw new Error("the image view is not there");
  const timing = await render();
  const total = timing.ipcMs + timing.drawMs + timing.paintMs;
  steps.push({ group, timing, total });
  const index = steps.filter((step) => step.group === group).length;
  await log(
    `step ${group} #${index} scale ${state.view.scale.toFixed(4)} out ${timing.outW}x${timing.outH}: ` +
      `request+transfer ${timing.ipcMs.toFixed(1)} ms, draw ${timing.drawMs.toFixed(1)} ms, paint ${timing.paintMs.toFixed(1)} ms, total ${total.toFixed(1)} ms`,
  );
}

const sorted = (values: number[]): number[] => [...values].sort((a, b) => a - b);
const median = (values: number[]): number => sorted(values)[Math.floor(values.length / 2)] ?? 0;
const percentile95 = (values: number[]): number => sorted(values)[Math.min(values.length - 1, Math.ceil(values.length * 0.95) - 1)] ?? 0;

async function summarize(): Promise<void> {
  const groups = [...new Set(steps.map((step) => step.group))];
  for (const group of groups) {
    const totals = steps.filter((step) => step.group === group).map((step) => step.total);
    const transfers = steps.filter((step) => step.group === group).map((step) => step.timing.ipcMs);
    await log(
      `summary ${group}: ${totals.length} steps, total median ${median(totals).toFixed(1)} ms, p95 ${percentile95(totals).toFixed(1)} ms, ` +
        `max ${Math.max(...totals).toFixed(1)} ms; request+transfer median ${median(transfers).toFixed(1)} ms`,
    );
  }
}

async function waitFor(condition: () => boolean, what: string): Promise<void> {
  const until = performance.now() + 15000;
  while (!condition()) {
    if (performance.now() > until) throw new Error(`timeout waiting for ${what} (error of the window: ${state.error ?? "none"})`);
    await pause(20);
  }
}

async function run(file: string): Promise<void> {
  window.addEventListener("error", (event) => void log(`window error: ${event.message}`));
  window.addEventListener("unhandledrejection", (event) => void log(`unhandled rejection: ${api.errorText(event.reason)}`));
  await waitFor(() => state.canvas.surface.width > 0, "the surface");

  // Time to first image: from the call to the frame after the first tile of the opened image was drawn.
  const started = performance.now();
  await openFile(file);
  // The single-image measurement runs in a maximized window, so the area is the one of the earlier measurements.
  if (state.activeId) await toggleMaximize(state.activeId);
  await waitFor(() => state.box.w > 0, "the image area");
  await log(
    `environment: devicePixelRatio ${window.devicePixelRatio}, screen ${screen.width}x${screen.height} css px, ` +
      `window ${window.innerWidth}x${window.innerHeight} css px, image area ${state.box.w.toFixed(0)}x${state.box.h.toFixed(0)} css px ` +
      `(${(state.box.w * state.dpr).toFixed(0)}x${(state.box.h * state.dpr).toFixed(0)} device px)`,
  );
  const opened = performance.now();
  const doc = state.doc;
  if (!doc) throw new Error(state.error ?? "the file did not open");
  await log(`opened ${doc.name} in ${(opened - started).toFixed(0)} ms (read ${doc.readMs.toFixed(0)}, stretch ${doc.stretchMs.toFixed(0)}, pyramid ${doc.pyramidMs.toFixed(0)}); view ${JSON.stringify(state.view)}`);
  await waitFor(() => viewControl.drawnGeneration === doc.generation, "the first tile");
  await nextFrame();
  const first = performance.now();
  await log(
    `open ${doc.name}: ${doc.width}x${doc.height}, ${doc.channels} channel(s) (${((doc.width * doc.height) / 1e6).toFixed(1)} MP); ` +
      `Rust: read ${doc.readMs.toFixed(0)} ms, stretch ${doc.stretchMs.toFixed(0)} ms, pyramid ${doc.pyramidMs.toFixed(0)} ms; ` +
      `open command ${(opened - started).toFixed(0)} ms, first image on screen ${(first - started).toFixed(0)} ms`,
  );

  const center = { x: state.box.w / 2, y: state.box.h / 2 };
  // Fit again for a tile of the Fit view that has been measured on its own.
  fit();
  await measure("fit");

  for (let i = 0; i < 8; i += 1) {
    zoomBy(1.3, center.x, center.y);
    await measure("zoom in");
  }
  showActualSize();
  await measure("100 %");

  // Pan by a screen-sized fraction in alternating directions, so the image stays in the area.
  const dx = Math.round(state.box.w / 8);
  const dy = Math.round(state.box.h / 8);
  for (let i = 0; i < 30; i += 1) {
    const sign = i < 15 ? 1 : -1;
    panTo(state.view.x + sign * dx, state.view.y + sign * dy);
    await measure("pan at 100 %");
  }
  for (let i = 0; i < 8; i += 1) {
    zoomBy(1 / 1.3, center.x, center.y);
    await measure("zoom out");
  }
  // Pan at about 40 %: the pyramid levels are what is sampled.
  zoomBy(0.4 / state.view.scale, center.x, center.y);
  await measure("40 %");
  for (let i = 0; i < 20; i += 1) {
    const sign = i < 10 ? 1 : -1;
    panTo(state.view.x + sign * dx, state.view.y + sign * dy);
    await measure("pan at 40 %");
  }
  fit();
  await measure("back to fit");

  // The readout under the pointer.
  const reads: number[] = [];
  for (let i = 0; i < 50; i += 1) {
    const at = performance.now();
    await api.pixelAt(state.activeId ?? "", (i * 97) % doc.width, (i * 53) % doc.height);
    reads.push(performance.now() - at);
  }
  await log(`pixel readout: median ${median(reads).toFixed(2)} ms, max ${Math.max(...reads).toFixed(2)} ms (50 reads)`);
  await summarize();
  await previewBench((doc.width * doc.height) / 1e6);
}

const STRETCH = "builtin.histogram-stretch";
const midtonesAt = (step: number, steps: number): number => 0.5 * Math.pow(0.05 / 0.5, step / steps);

/** Waits until the session holds a ready live preview picture newer than `revision`. */
async function previewAfter(revision: number): Promise<number> {
  const until = performance.now() + 15000;
  for (;;) {
    const preview = state.session?.preview;
    if (preview && preview.revision > revision && preview.status === "ready") return preview.revision;
    if (preview?.status === "failed") throw new Error(preview.error ?? "the preview failed");
    if (performance.now() > until) throw new Error("timeout waiting for the live preview");
    await new Promise((resolve) => setTimeout(resolve, 1));
  }
}

/** The live preview while a slider is dragged, and apply, undo, redo and the export (SIDEREA-239). */
async function previewBench(megapixels: number): Promise<void> {
  fit();
  await measure("fit before preview");
  selectModule(STRETCH);
  await new Promise((resolve) => setTimeout(resolve, 100));
  const render = viewControl.renderNow;
  if (!render) throw new Error("the image view is not there");

  // One value at a time: from the change of the control to the new picture on the canvas.
  const ready: number[] = [];
  const drawn: number[] = [];
  let revision = state.session?.preview.revision ?? 0;
  for (let i = 0; i <= 30; i += 1) {
    const started = performance.now();
    setValue("midtones", { number: midtonesAt(i, 30) });
    revision = await previewAfter(revision);
    const arrived = performance.now();
    await render(false);
    const tile = performance.now();
    if (i > 0) {
      ready.push(arrived - started);
      drawn.push(tile - started);
    }
    await log(`preview step ${i}: picture ready ${(arrived - started).toFixed(1)} ms, tile drawn ${(tile - started).toFixed(1)} ms`);
  }
  await log(
    `summary preview (one value at a time, ${ready.length} steps, ${megapixels.toFixed(1)} MP image, debounce included): ` +
      `picture ready median ${median(ready).toFixed(1)} ms p95 ${percentile95(ready).toFixed(1)} ms; ` +
      `new tile on the canvas median ${median(drawn).toFixed(1)} ms p95 ${percentile95(drawn).toFixed(1)} ms max ${Math.max(...drawn).toFixed(1)} ms`,
  );

  // A drag: a value every 16 ms, 60 values; from the last value to the picture on the canvas.
  const afterDrag: number[] = [];
  for (let run = 0; run < 5; run += 1) {
    for (let i = 0; i < 60; i += 1) {
      setValue("midtones", { number: midtonesAt((i + run * 7) % 60, 60) });
      await new Promise((resolve) => setTimeout(resolve, 16));
    }
    // A picture of an earlier value of the drag may still land; only one that is newer than this call counts.
    revision = state.session?.preview.revision ?? revision;
    const started = performance.now();
    setValue("midtones", { number: 0.2 + run * 0.05 });
    revision = await previewAfter(revision);
    await render(false);
    afterDrag.push(performance.now() - started);
  }
  await log(`summary preview after a drag (5 drags of 60 values every 16 ms): last value to tile ${afterDrag.map((v) => v.toFixed(1)).join(", ")} ms, median ${median(afterDrag).toFixed(1)} ms`);

  // Apply, undo, redo: the command, and the new tile.
  setValue("midtones", { number: 0.15 });
  await previewAfter(revision);
  let started = performance.now();
  await applySelected();
  const applied = performance.now() - started;
  started = performance.now();
  await render(false);
  await log(`apply on ${megapixels.toFixed(1)} MP: command ${applied.toFixed(0)} ms, new tile ${(performance.now() - started).toFixed(1)} ms; history ${state.session?.history.length} entries, active ${state.session?.active}`);
  started = performance.now();
  await undo();
  await render(false);
  await log(`undo: ${(performance.now() - started).toFixed(0)} ms including the new tile; active ${state.session?.active}`);
  started = performance.now();
  await redo();
  await render(false);
  await log(`redo: ${(performance.now() - started).toFixed(0)} ms including the new tile; active ${state.session?.active}`);

  const out = await api.benchOut();
  if (out) {
    for (const [kind, name] of [["tiff16", "bench.tif"], ["png16", "bench.png"]] as const) {
      started = performance.now();
      await api.exportImage(`${out}/${name}`, kind);
      await log(`export ${kind}: ${(performance.now() - started).toFixed(0)} ms (${megapixels.toFixed(1)} MP)`);
    }
  }
}

/** Six or more windows: moving, zooming and what the process holds (SIDEREA-248). The files are separated by commas. */
async function runWindows(files: string[]): Promise<void> {
  window.addEventListener("error", (event) => void log(`window error: ${event.message}`));
  window.addEventListener("unhandledrejection", (event) => void log(`unhandled rejection: ${api.errorText(event.reason)}`));
  await log(`page: visibilityState ${document.visibilityState}, hasFocus ${document.hasFocus()}`);
  await waitFor(() => state.canvas.surface.width > 0, "the surface");
  await log(
    `environment: devicePixelRatio ${window.devicePixelRatio}, window ${window.innerWidth}x${window.innerHeight} css px, ` +
      `surface ${state.canvas.surface.width.toFixed(0)}x${state.canvas.surface.height.toFixed(0)} css px, ${files.length} images`,
  );
  const memory = async (when: string): Promise<void> => {
    const usage = await api.usage();
    await log(`memory ${when}: ${usage.memoryBytes === null ? "unknown" : (usage.memoryBytes / 1048576).toFixed(0)} MB`);
  };
  await memory("before opening");
  for (const file of files) {
    const started = performance.now();
    await openFile(file);
    const doc = state.doc;
    await log(`opened ${doc?.name ?? file} in ${(performance.now() - started).toFixed(0)} ms (read ${doc?.readMs.toFixed(0)}, stretch ${doc?.stretchMs.toFixed(0)}, pyramid ${doc?.pyramidMs.toFixed(0)})`);
  }
  await memory(`with ${Object.keys(state.windows).length} windows open`);
  await tileWindows();
  const windows = Object.values(state.windows);
  await waitFor(() => windows.every((w) => w.box.w > 0), "the area of every window");
  for (const w of windows) await activateWindow(w.id);
  await nextFrame();
  const sizes = windows.map((w) => `${w.box.w.toFixed(0)}x${w.box.h.toFixed(0)}`).join(" ");
  await log(`tiled: areas ${sizes}`);

  // Moving: the command that moves a window answers the new arrangement; one call at a time as a drag sends them.
  const first = windows[0];
  if (!first) throw new Error("no window");
  await cascadeWindows();
  const moves: number[] = [];
  const frame = state.canvas.desktops[state.canvas.activeIndex]?.windows.find((w) => w.id === first.id)?.frame;
  if (!frame) throw new Error("no frame");
  for (let i = 0; i < 200; i += 1) {
    const at = performance.now();
    await api.moveWindow(first.id, frame.x + (i % 100) * 3, frame.y + (i % 50) * 2);
    moves.push(performance.now() - at);
  }
  await log(`move window (200 commands, the arrangement answered): median ${median(moves).toFixed(2)} ms, p95 ${percentile95(moves).toFixed(2)} ms, max ${Math.max(...moves).toFixed(2)} ms`);

  // A drag as the interface does it: a position every 16 ms through the coalescing sender, six windows stand on the surface.
  const dragFrames: number[] = [];
  for (let i = 0; i < 120; i += 1) {
    const at = performance.now();
    dragWindowTo(first.id, frame.x + i * 2, frame.y + i);
    await pause(16);
    dragFrames.push(performance.now() - at);
  }
  await log(`drag of one window (120 positions every 16 ms): interval median ${median(dragFrames).toFixed(1)} ms, p95 ${percentile95(dragFrames).toFixed(1)} ms, max ${Math.max(...dragFrames).toFixed(1)} ms`);

  // Zoom in all windows at once: every step asks for the tile of every window together, as six windows on the surface do.
  await tileWindows();
  await waitFor(() => windows.every((w) => w.box.w > 0), "the area of every window");
  const stepTotals: number[] = [];
  for (let step = 0; step < 10; step += 1) {
    const pending: Promise<unknown>[] = [];
    const started = performance.now();
    for (const w of windows) {
      zoomBy(1.3, w.box.w / 2, w.box.h / 2, w.id);
      const request = renderRequest(w.view, w.box, w.dpr);
      pending.push(api.renderView(w.id, { generation: w.doc.generation, ...request }));
    }
    await Promise.all(pending);
    await nextFrame();
    stepTotals.push(performance.now() - started);
    await log(`zoom step ${step + 1}: ${windows.length} tiles together ${(performance.now() - started).toFixed(1)} ms`);
  }
  await log(`summary zoom of ${windows.length} windows together: median ${median(stepTotals).toFixed(1)} ms, p95 ${percentile95(stepTotals).toFixed(1)} ms, max ${Math.max(...stepTotals).toFixed(1)} ms`);

  // The active window through the whole path (request, transfer, canvas, frame) while the others stand still.
  const single: number[] = [];
  for (let i = 0; i < 12; i += 1) {
    const w = windows[i % windows.length];
    if (!w) continue;
    await activateWindow(w.id);
    panTo(w.view.x + 20, w.view.y + 10, w.id);
    await pause(20);
    const render = viewControl.renderNow;
    if (!render) continue;
    const timing = await render();
    single.push(timing.ipcMs + timing.drawMs + timing.paintMs);
  }
  await log(`summary pan of the active window, ${windows.length} windows open: median ${median(single).toFixed(1)} ms, p95 ${percentile95(single).toFixed(1)} ms`);
  await memory("after the measurement");
}

export async function runBenchIfRequested(): Promise<void> {
  const file = await api.benchFile();
  if (!file) return;
  try {
    const files = file.split(",").filter((entry) => entry.length > 0);
    if (files.length > 1) await runWindows(files);
    else await run(file);
    await log("done");
  } catch (error) {
    await log(`failed: ${api.errorText(error)}`);
  } finally {
    await api.benchExit();
  }
}
