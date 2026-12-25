<script setup lang="ts">
import { t } from "../i18n";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import * as api from "../api";
import { imagePixel, imagePosition, liveTransform, renderRequest, tileCssSize, type Size, type View } from "../logic/viewport";
import { crosshairKey, crosshairPath } from "../logic/crosshair";
import { gestureFactor, wheelAction } from "../logic/inputGestures";
import { platform } from "../commands";
import ComparisonDivider from "./ComparisonDivider.vue";
import CropOverlay from "./CropOverlay.vue";
import { CROP_MODULE_ID } from "../logic/crop";
import { clipRightInset } from "../logic/comparison";
import { brushCursorSize, isPainted, maskTint, overlayWorksOutside } from "../logic/mask";
import {
  activateWindow, fit, hideCrosshair, moveCrosshair, panTo, refreshCrosshairReadout, setBox, setDpr, state, strokeEnd, strokeMove, strokeStart, viewControl,
  zoomBy, type TileTiming,
} from "../state";

// The image area of one window. The window never holds the image: it asks Rust for the visible part in device pixels and draws it on a
// canvas. While the view changes (wheel, pinch, drag) the last tile is moved and scaled with a CSS transform, so the image follows at once,
// and a sharp tile for the newest view is requested as soon as the previous request is answered (one request at a time, the newest view wins).
// While a blink runs in this window, the tile is that of the image the blink shows, with the view of this window.

const props = defineProps<{ windowId: string }>();

const box = ref<HTMLElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);
const beforeCanvas = ref<HTMLCanvasElement | null>(null);

/** The window this area belongs to. */
const win = computed(() => state.windows[props.windowId]);
/** The window whose image is drawn: this one, or the image the blink shows. */
const shown = computed(() => (state.blink && state.blinkLead === props.windowId ? (state.windows[state.blink.current] ?? win.value) : win.value));
/** The tools (mask, paint mode, inspector) work on the active window only. */
const isActive = computed(() => state.activeId === props.windowId);
/** The before/after divider shows while the live preview runs for the open module (not for the crop, not while a blink brings in another image). */
const splitActive = computed(
  () =>
    isActive.value &&
    state.livePreview &&
    state.selectedId !== null &&
    state.selectedId !== CROP_MODULE_ID &&
    win.value?.session?.preview.hasPicture === true &&
    shown.value === win.value,
);
/** Where the divider stands in the area; the picture left of it is the image without the preview. */
const splitLineX = ref<number | null>(null);
watch(splitActive, (on) => {
  if (!on) splitLineX.value = null;
});
const beforeStyle = computed(() =>
  splitLineX.value === null || !win.value ? { visibility: "hidden" as const } : { clipPath: `inset(0 ${clipRightInset(splitLineX.value, win.value.box.w)}px 0 0)` },
);

/** The view, the area size and the pixel ratio the tile on the canvas was rendered for. */
interface Tile {
  view: View;
  box: Size;
  dpr: number;
}
const tile = ref<Tile | null>(null);

const nextFrame = (): Promise<void> => new Promise((resolve) => {
    // A window that is not on screen paints no frames: do not wait for ever.
    setTimeout(resolve, 100);
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });

/** The painted mask is laid over the tile while a painted mask kind is chosen and there is something painted. */
const overlay = (): api.RenderRequest["overlay"] =>
  isActive.value && state.showMask && win.value?.session?.paint.hasMask && isPainted(state.mask.kind)
    ? { ...maskTint(getComputedStyle(document.documentElement).getPropertyValue("--mask-tint")), outside: overlayWorksOutside(state.mask.kind) }
    : undefined;

const keyOfState = (): string => {
  const w = win.value;
  const s = shown.value;
  return JSON.stringify([s?.id, s?.doc.generation, s?.revision, w?.view, w?.box, w?.dpr, overlay() !== undefined, state.mask.kind, splitActive.value]);
};
let lastKey = "";
/** The message this view put into `state.error` when a picture could not be drawn, so a later good picture takes back exactly that message. */
let drawFailure: string | null = null;
let running: Promise<void> | null = null;

/** Draws the tile for the current view. With `measure` it also waits for the next painted frame (the bench; a normal tile does not wait). */
async function renderTile(measure: boolean): Promise<TileTiming | null> {
  const w = win.value;
  const source = shown.value;
  const target = canvas.value;
  if (!w || !source || !target || w.box.w === 0) return null;
  const key = keyOfState();
  lastKey = key;
  const view = { ...w.view };
  const area = { ...w.box };
  const dpr = w.dpr;
  const request = renderRequest(view, area, dpr);
  const started = performance.now();
  try {
    const asked = { generation: source.doc.generation, ...request, overlay: overlay() };
    const withBefore = splitActive.value;
    const [rgba, beforeRgba] = await Promise.all([api.renderView(source.id, asked), withBefore ? api.renderViewBefore(source.id, asked) : undefined]);
    const received = performance.now();
    // Another image has taken over meanwhile.
    if (shown.value?.doc.generation !== source.doc.generation || shown.value?.id !== source.id) return null;
    if (target.width !== request.outW || target.height !== request.outH) {
      target.width = request.outW;
      target.height = request.outH;
    }
    target.getContext("2d")?.putImageData(new ImageData(rgba, request.outW, request.outH), 0, 0);
    const beforeTarget = beforeCanvas.value;
    if (beforeRgba && beforeTarget) {
      if (beforeTarget.width !== request.outW || beforeTarget.height !== request.outH) {
        beforeTarget.width = request.outW;
        beforeTarget.height = request.outH;
      }
      beforeTarget.getContext("2d")?.putImageData(new ImageData(beforeRgba, request.outW, request.outH), 0, 0);
    }
    tile.value = { view, box: area, dpr };
    const drawn = performance.now();
    viewControl.drawnGeneration = source.doc.generation;
    if (drawFailure !== null && state.error === drawFailure) state.error = null;
    drawFailure = null;
    if (measure) await nextFrame();
    return { ipcMs: received - started, drawMs: drawn - received, paintMs: performance.now() - drawn, outW: request.outW, outH: request.outH };
  } catch (error) {
    // An image that was replaced or closed while the request was on its way is not an error of the window.
    lastKey = "";
    if (shown.value?.doc.generation === source.doc.generation) {
      drawFailure = t("The picture could not be drawn: %@", api.errorText(error));
      state.error = drawFailure;
    }
    return null;
  }
}

/** Draws tiles until the one on the canvas is the one for the current view. */
function schedule(): void {
  if (running) return;
  running = drawUntilCurrent().finally(() => {
    running = null;
  });
}

async function drawUntilCurrent(): Promise<void> {
  // The first await comes before anything is drawn, so `running` is set by the time this body goes on.
  await Promise.resolve();
  while (keyOfState() !== lastKey && win.value && win.value.box.w > 0) {
    if ((await renderTile(false)) === null && lastKey === "") break;
  }
}

// The bench draws one tile for the current view of the active window, after the running ones, and reports what it took.
function offerToBench(): void {
  viewControl.renderNow = async (measure = true) => {
    while (running) await running;
    const timing = await renderTile(measure);
    if (!timing) throw new Error("no tile was drawn");
    return timing;
  };
}
watch(isActive, (active) => active && offerToBench(), { immediate: true });

watch(
  () => [shown.value?.id, shown.value?.doc.generation, shown.value?.revision, win.value?.view.scale, win.value?.view.x, win.value?.view.y, win.value?.box.w, win.value?.box.h, win.value?.dpr, state.showMask, state.mask.kind, win.value?.session?.paint.hasMask, splitActive.value],
  () => schedule(),
  { flush: "post" },
);

/** The style of the canvas: the tile moves with the view until a sharp one arrives. */
const tileStyle = computed(() => {
  const t = tile.value;
  const w = win.value;
  if (!t || !w) return { visibility: "hidden" as const };
  const m = liveTransform(t.view, w.view);
  // The tile has a whole number of device pixels; its CSS size is that over the pixel ratio, so it is never resampled.
  const css = tileCssSize(t.box, t.dpr);
  return { width: `${css.w}px`, height: `${css.h}px`, transform: `translate(${m.tx}px, ${m.ty}px) scale(${m.k})` };
});

// ---- size and pixel ratio ----------------------------------------------------------------------------------------------

let observer: ResizeObserver | undefined;
let ratioQuery: MediaQueryList | undefined;

function watchRatio(): void {
  ratioQuery?.removeEventListener("change", watchRatio);
  ratioQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
  // A window moved to another display changes the ratio; the query then no longer matches and fires once.
  ratioQuery.addEventListener("change", watchRatio, { once: true });
  setDpr(window.devicePixelRatio || 1, props.windowId);
}

onMounted(() => {
  const el = box.value;
  if (!el) return;
  observer = new ResizeObserver(([entry]) => {
    if (entry) setBox({ w: entry.contentRect.width, h: entry.contentRect.height }, props.windowId);
  });
  observer.observe(el);
  el.addEventListener("wheel", onWheel, { passive: false });
  // The pinch of a trackpad in WebKit (the Mac); the other web views send it as a wheel event with Ctrl held.
  el.addEventListener("gesturestart", onGestureStart as EventListener);
  el.addEventListener("gesturechange", onGestureChange as EventListener);
  window.addEventListener("keydown", onKeyChange);
  window.addEventListener("keyup", onKeyChange);
  watchRatio();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  box.value?.removeEventListener("wheel", onWheel);
  box.value?.removeEventListener("gesturestart", onGestureStart as EventListener);
  box.value?.removeEventListener("gesturechange", onGestureChange as EventListener);
  window.removeEventListener("keydown", onKeyChange);
  window.removeEventListener("keyup", onKeyChange);
  ratioQuery?.removeEventListener("change", watchRatio);
});

// ---- pointer -----------------------------------------------------------------------------------------------------------

/** The pointer in CSS pixels of the area. */
function point(event: { clientX: number; clientY: number }): { x: number; y: number } {
  const rect = box.value?.getBoundingClientRect();
  return { x: event.clientX - (rect?.left ?? 0), y: event.clientY - (rect?.top ?? 0) };
}

let grab: { x: number; y: number } | null = null;
const dragging = ref(false);
/** A stroke of the painted mask is going: the pointer paints instead of moving the image. */
const stroking = ref(false);
/** While Space is held the pointer moves the image even in paint mode. */
let spaceHeld = false;
const brushAt = ref<{ x: number; y: number } | null>(null);
const paintMode = computed(() => isActive.value && state.paintMode);

const imagePoint = (p: { x: number; y: number }): { x: number; y: number } => imagePosition(win.value?.view ?? { scale: 1, x: 0, y: 0 }, p.x, p.y, win.value?.dpr ?? 1);
const paints = (event: PointerEvent): boolean => paintMode.value && event.button === 0 && !spaceHeld;

function onPointerDown(event: PointerEvent): void {
  const w = win.value;
  // The first click on a window only makes it the active one; the next works in it.
  if (!w) return;
  if (!isActive.value) {
    void activateWindow(props.windowId);
    return;
  }
  if (event.button !== 0 && !(paintMode.value && event.button === 2)) return;
  const p = point(event);
  if (paints(event)) {
    stroking.value = true;
    const at = imagePoint(p);
    void strokeStart(at.x, at.y);
    box.value?.setPointerCapture(event.pointerId);
    return;
  }
  grab = { x: p.x - w.view.x, y: p.y - w.view.y };
  dragging.value = true;
  box.value?.setPointerCapture(event.pointerId);
}

function onKeyChange(event: KeyboardEvent): void {
  if (event.code === "Space") spaceHeld = event.type === "keydown";
}

// The pixel crosshair (SIDEREA-269): Alt and an arrow key move it by one image pixel (Shift: ten) and show it when it is not there yet,
// Escape takes it away. The keys work with the focus in the area of the active window.
function onKeyDown(event: KeyboardEvent): void {
  if (!isActive.value) return;
  const move = crosshairKey(event);
  if (move) {
    event.preventDefault();
    event.stopPropagation();
    moveCrosshair(move.dx, move.dy, props.windowId);
  } else if (event.key === "Escape" && hideCrosshair(props.windowId)) {
    event.preventDefault();
    event.stopPropagation();
  }
}

/** The crosshair as lines over the tile, placed from the view of the window (CSS pixels of the area). */
const crosshair = computed(() => {
  const w = win.value;
  return w?.crosshair && w.box.w > 0 ? crosshairPath(w.view, w.box, w.dpr, w.crosshair) : null;
});

// The picture under the crosshair changed (an edit, undo, a preview): its values are read again.
watch(
  () => [shown.value?.doc.generation, win.value?.revision],
  () => void refreshCrosshairReadout(props.windowId),
);

// The values under the pointer: one request at a time, the newest position wins.
let readoutBusy = false;
let readoutNext: { x: number; y: number } | null = null;

async function readOut(position: { x: number; y: number } | null): Promise<void> {
  const w = win.value;
  if (!w) return;
  if (!position) {
    w.readout = null;
    return;
  }
  if (readoutBusy) {
    readoutNext = position;
    return;
  }
  readoutBusy = true;
  try {
    let current: { x: number; y: number } | null = position;
    while (current) {
      w.readout = await api.pixelAt(shown.value?.id ?? props.windowId, current.x, current.y);
      current = readoutNext;
      readoutNext = null;
    }
  } catch {
    w.readout = null;
  } finally {
    readoutBusy = false;
  }
}

function onPointerMove(event: PointerEvent): void {
  const w = win.value;
  if (!w) return;
  const p = point(event);
  brushAt.value = p;
  if (stroking.value) {
    const at = imagePoint(p);
    void strokeMove(at.x, at.y);
  }
  if (grab) panTo(p.x - grab.x, p.y - grab.y, props.windowId);
  const pixel = imagePixel(w.view, { w: w.doc.width, h: w.doc.height }, p.x, p.y, w.dpr);
  void readOut(pixel);
}

function onPointerUp(event: PointerEvent): void {
  if (stroking.value) {
    stroking.value = false;
    void strokeEnd();
  }
  grab = null;
  dragging.value = false;
  if (box.value?.hasPointerCapture(event.pointerId)) box.value.releasePointerCapture(event.pointerId);
}

// The wheel and the trackpad (`logic/inputGestures.ts`): two fingers or the wheel move the image, a pinch or Ctrl and the wheel zoom.
function onWheel(event: WheelEvent): void {
  const w = win.value;
  if (!w) return;
  event.preventDefault();
  const action = wheelAction(event, platform);
  if (action.kind === "zoom") {
    const p = point(event);
    zoomBy(action.factor, p.x, p.y, props.windowId);
  } else panTo(w.view.x + action.dx, w.view.y + action.dy, props.windowId);
  onPointerMove(event as unknown as PointerEvent);
}

/** The event of a pinch in WebKit; it is not part of the DOM typings. */
interface GestureLike extends Event {
  scale: number;
  clientX: number;
  clientY: number;
}
let gestureScale = 1;
function onGestureStart(event: GestureLike): void {
  event.preventDefault();
  gestureScale = 1;
}
function onGestureChange(event: GestureLike): void {
  if (!win.value) return;
  event.preventDefault();
  const p = point(event);
  zoomBy(gestureFactor(gestureScale, event.scale), p.x, p.y, props.windowId);
  gestureScale = event.scale;
}

// A double click switches between Fit and 100 % around the pointer.
function onDoubleClick(event: MouseEvent): void {
  const w = win.value;
  if (!w) return;
  if (w.fitted) {
    const p = point(event);
    zoomBy(1 / w.view.scale, p.x, p.y, props.windowId);
  } else fit(props.windowId);
}

const label = computed(() => (shown.value ? t("%@, %lld by %lld pixels", shown.value.doc.name, shown.value.doc.width, shown.value.doc.height) : t("Image area")));
</script>

<template>
  <div
    ref="box"
    class="view"
    :class="{ dropping: state.dropping, dragging, painting: paintMode, inactive: !isActive }"
    role="group"
    :aria-label="t('Image area of %@', win?.doc.name ?? t('a window'))"
    tabindex="0"
    :data-image-area="props.windowId"
    @keydown="onKeyDown"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @pointerleave="readOut(null); brushAt = null"
    @contextmenu="paintMode && $event.preventDefault()"
    @dblclick="onDoubleClick"
  >
    <div class="picture" role="img" :aria-label="label">
      <canvas ref="canvas" class="tile" :style="tileStyle"></canvas>
      <!-- The image without the preview, cut at the divider; the preview is the canvas below it. -->
      <div v-if="splitActive" class="before" :style="beforeStyle">
        <canvas ref="beforeCanvas" class="tile" :style="tileStyle"></canvas>
      </div>
    </div>

    <ComparisonDivider v-if="splitActive" :window-id="props.windowId" @line="splitLineX = $event" />

    <!-- The keyboard crosshair: a dark line under a light one, so it shows on stars and on sky. The values are in the status bar. -->
    <svg v-if="crosshair && win" class="crosshair" :width="win.box.w" :height="win.box.h" aria-hidden="true">
      <path :d="crosshair" class="dark" />
      <path :d="crosshair" class="light" />
    </svg>

    <CropOverlay :window-id="props.windowId" />

    <div
      v-if="paintMode && brushAt && !dragging && win"
      class="brush"
      :style="{ width: `${brushCursorSize(state.brush, win.view.scale, win.dpr)}px`, height: `${brushCursorSize(state.brush, win.view.scale, win.dpr)}px`, left: `${brushAt.x}px`, top: `${brushAt.y}px` }"
      aria-hidden="true"
    ></div>
  </div>
</template>

<style scoped>
.view {
  position: relative;
  overflow: hidden;
  background: var(--canvas);
  color: var(--on-canvas);
  touch-action: none;
}
.view.dragging {
  cursor: grabbing;
}
.view.painting {
  cursor: crosshair;
}
.brush {
  position: absolute;
  min-width: var(--s-4);
  min-height: var(--s-4);
  transform: translate(-50%, -50%);
  border: var(--hairline) solid var(--on-canvas);
  border-radius: 50%;
  box-shadow: 0 0 0 var(--hairline) var(--scrim);
  pointer-events: none;
}
/* The focus ring sits inside the area, where the window around it does not cut it off. */
.view:focus-visible {
  outline-offset: calc(-1 * var(--focus-w));
}
.crosshair {
  position: absolute;
  left: 0;
  top: 0;
  pointer-events: none;
}
.crosshair path {
  fill: none;
}
.crosshair .dark {
  stroke: var(--scrim);
  stroke-width: 3px;
}
.crosshair .light {
  stroke: var(--on-canvas);
  stroke-width: var(--hairline);
}
.view.dropping {
  outline: var(--focus-w) solid var(--accent);
  outline-offset: calc(-1 * var(--focus-w));
}
.picture {
  position: absolute;
  inset: 0;
}
.before {
  position: absolute;
  inset: 0;
}
.tile {
  position: absolute;
  left: 0;
  top: 0;
  transform-origin: 0 0;
  /* Zoomed in, the pixels stay hard squares: the live transform of a tile is nearest neighbour as well. */
  image-rendering: pixelated;
}
</style>
