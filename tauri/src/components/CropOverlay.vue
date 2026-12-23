<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  aspectOfValues, centreCrossArm, CROP_MODULE_ID, dragged, drawn, fitted, handleAt, heightOf, isFull, marginsFromValues, rectFromMargins, sameAspect,
  sameRect, thirdsLines, valuesWithRect, widthOf, type CropHandle, type CropRect, type ImageSize,
} from "../logic/crop";
import { imagePosition, imageToScreen } from "../logic/viewport";
import { setValues, state } from "../state";
import { currentImageSize } from "../stretch";

// The crop rectangle over the image (SIDEREA-272; Swift: `CropOverlayView` and the drag code of `ZoomableImageView`): while the Crop module is
// open, its four margins are a rectangle on the image that can be drawn and dragged. The geometry is `logic/crop.ts`; this draws it in screen
// pixels (so the lines and grips keep their size at every zoom) and turns the pointer into image pixels. The four number fields of the module
// are the same values, so they follow the rectangle and the rectangle follows them; they are also the way to set it with the keyboard, which
// is why the overlay itself is hidden from assistive technology.
const props = defineProps<{ windowId: string }>();

const win = computed(() => state.windows[props.windowId]);
/** The rectangle is edited in the active window only, with the Crop module open and not while the pointer paints a mask. */
const active = computed(() => state.selectedId === CROP_MODULE_ID && state.activeId === props.windowId && !state.paintMode && win.value !== undefined);

/** How far from an edge or corner the pointer still takes hold of it, in screen pixels (Swift: `cropGrabDistance`). */
const GRAB_DISTANCE = 7;
const GRIP_SIZE = 8;
const CROSS_ARM = 10;

// The image as it is now: a step that changes the geometry makes it another size than the file the window was opened with.
const size = ref<ImageSize | null>(null);
let sizeToken = 0;
async function readSize(): Promise<void> {
  const token = ++sizeToken;
  try {
    const current = await currentImageSize();
    if (token === sizeToken) size.value = current;
  } catch {
    if (token === sizeToken) size.value = null;
  }
}
watch(
  () => [active.value, state.session?.active, state.session?.history.length, win.value?.doc.generation],
  () => {
    if (active.value) void readSize();
  },
  { immediate: true },
);

const aspect = computed(() => aspectOfValues(state.values));
/** The rectangle the margins describe; null while there is no size, or the margins leave the whole image (nothing drawn yet). */
const rect = computed<CropRect | null>(() => {
  if (!size.value) return null;
  const current = rectFromMargins(marginsFromValues(state.values), size.value);
  return isFull(current, size.value) ? null : current;
});

/** Choosing another format reshapes a rectangle that is already drawn (same centre and area); with nothing drawn it changes nothing, and
 * choosing Free leaves it as it is. */
watch(aspect, (next, previous) => {
  if (!active.value || !size.value || !rect.value || next === null || sameAspect(next, previous)) return;
  setValues(valuesWithRect(state.values, fitted(rect.value, next, size.value), size.value));
});

// ---- drawing -----------------------------------------------------------------------------------------------------------

/** A position of the image in the pixels of the area. */
const screen = (x: number, y: number): { x: number; y: number } => {
  const view = win.value;
  return view ? imageToScreen(view.view, x, y, view.dpr) : { x: 0, y: 0 };
};

const frame = computed(() => {
  const r = rect.value;
  if (!r) return null;
  const from = screen(r.minX, r.minY);
  const to = screen(r.maxX, r.maxY);
  return { x: from.x, y: from.y, w: to.x - from.x, h: to.y - from.y };
});

const grips = computed(() => {
  const f = frame.value;
  if (!f) return [];
  const xs = [f.x, f.x + f.w / 2, f.x + f.w];
  const ys = [f.y, f.y + f.h / 2, f.y + f.h];
  return ys.flatMap((y, row) => xs.flatMap((x, column) => (row === 1 && column === 1 ? [] : [{ x: x - GRIP_SIZE / 2, y: y - GRIP_SIZE / 2 }])));
});

const thirds = computed(() => {
  const r = rect.value;
  if (!r) return null;
  const lines = thirdsLines(r);
  return { xs: lines.xs.map((x) => screen(x, r.minY).x), ys: lines.ys.map((y) => screen(r.minX, y).y) };
});

/** The centre cross: its arm is in screen pixels, capped at a quarter of the rectangle's shorter side (in image pixels). */
const cross = computed(() => {
  const r = rect.value;
  const f = frame.value;
  const view = win.value;
  if (!r || !f || !view) return null;
  const imagePerScreen = view.dpr / view.view.scale;
  const arm = centreCrossArm(r, CROSS_ARM * imagePerScreen) / imagePerScreen;
  return { x: f.x + f.w / 2, y: f.y + f.h / 2, arm };
});

const dim = computed(() => {
  const f = frame.value;
  const view = win.value;
  if (!f || !view) return "";
  return `M0 0H${view.box.w}V${view.box.h}H0Z M${f.x} ${f.y}h${f.w}v${f.h}h${-f.w}Z`;
});

const plate = computed(() => (rect.value ? `${widthOf(rect.value)} × ${heightOf(rect.value)}` : ""));

// ---- the pointer -------------------------------------------------------------------------------------------------------

const root = ref<HTMLElement | null>(null);
/** The crop drag in progress: what was grabbed (null: a new rectangle), where it started and the rectangle then. */
let drag: { handle: CropHandle | null; start: { x: number; y: number }; rect: CropRect | null } | null = null;
const hover = ref<CropHandle | null>(null);

function imagePoint(event: PointerEvent): { x: number; y: number } {
  const bounds = root.value?.getBoundingClientRect();
  const view = win.value;
  return imagePosition(view?.view ?? { scale: 1, x: 0, y: 0 }, event.clientX - (bounds?.left ?? 0), event.clientY - (bounds?.top ?? 0), view?.dpr ?? 1);
}

/** The reach of a grab in image pixels: a fixed distance on screen, so it is the same at every zoom (capped for a small rectangle). */
function reach(): number {
  const view = win.value;
  return GRAB_DISTANCE * ((view?.dpr ?? 1) / (view?.view.scale ?? 1));
}

const handleUnder = (point: { x: number; y: number }): CropHandle | null => (rect.value ? handleAt(rect.value, point.x, point.y, reach()) : null);

function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0 || !size.value) return;
  // The drag is ours: the image behind must not move with it.
  event.stopPropagation();
  event.preventDefault();
  const point = imagePoint(event);
  drag = { handle: handleUnder(point), start: point, rect: rect.value };
  root.value?.setPointerCapture(event.pointerId);
}

function onPointerMove(event: PointerEvent): void {
  const point = imagePoint(event);
  if (!drag || !size.value) {
    hover.value = handleUnder(point);
    return;
  }
  const image = size.value;
  const updated =
    drag.handle !== null && drag.rect
      ? dragged(drag.rect, drag.handle, point.x - drag.start.x, point.y - drag.start.y, image, aspect.value)
      : drawn(drag.start.x, drag.start.y, point.x, point.y, image, aspect.value);
  if (updated && !sameRect(updated, rect.value)) setValues(valuesWithRect(state.values, updated, image));
}

function onPointerUp(event: PointerEvent): void {
  drag = null;
  if (root.value?.hasPointerCapture(event.pointerId)) root.value.releasePointerCapture(event.pointerId);
}

/** The cursor says what a press does: draw, move, or resize along the edge or corner it is on. */
const cursor = computed(() => {
  if (drag) return undefined;
  switch (hover.value) {
    case "topLeft":
    case "bottomRight":
      return "nwse-resize";
    case "topRight":
    case "bottomLeft":
      return "nesw-resize";
    case "top":
    case "bottom":
      return "ns-resize";
    case "left":
    case "right":
      return "ew-resize";
    case "body":
      return "move";
    default:
      return "crosshair";
  }
});
</script>

<template>
  <div
    v-if="active"
    ref="root"
    class="crop"
    :style="{ cursor }"
    aria-hidden="true"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @pointerleave="hover = null"
    @dblclick.stop
  >
    <svg v-if="frame" class="draw">
      <path class="dim" :d="dim" fill-rule="evenodd" />
      <g v-if="thirds" class="thirds">
        <template v-for="(x, index) in thirds.xs" :key="`x${index}`">
          <line class="under" :x1="x" :x2="x" :y1="frame.y" :y2="frame.y + frame.h" />
          <line class="over" :x1="x" :x2="x" :y1="frame.y" :y2="frame.y + frame.h" />
        </template>
        <template v-for="(y, index) in thirds.ys" :key="`y${index}`">
          <line class="under" :x1="frame.x" :x2="frame.x + frame.w" :y1="y" :y2="y" />
          <line class="over" :x1="frame.x" :x2="frame.x + frame.w" :y1="y" :y2="y" />
        </template>
      </g>
      <rect class="border under" :x="frame.x" :y="frame.y" :width="frame.w" :height="frame.h" />
      <rect class="border over" :x="frame.x" :y="frame.y" :width="frame.w" :height="frame.h" />
      <g v-if="cross" class="cross">
        <path class="border under" :d="`M${cross.x - cross.arm} ${cross.y}H${cross.x + cross.arm}M${cross.x} ${cross.y - cross.arm}V${cross.y + cross.arm}`" />
        <path class="border over" :d="`M${cross.x - cross.arm} ${cross.y}H${cross.x + cross.arm}M${cross.x} ${cross.y - cross.arm}V${cross.y + cross.arm}`" />
      </g>
      <rect v-for="(grip, index) in grips" :key="index" class="grip" :x="grip.x" :y="grip.y" :width="GRIP_SIZE" :height="GRIP_SIZE" />
    </svg>
    <span v-if="frame" class="plate mono" :style="{ left: `${frame.x + 12}px`, top: `${frame.y + 12}px` }">{{ plate }}</span>
  </div>
</template>

<style scoped>
/* The colours are the dark Carbon tokens: the image area is dark in every appearance. */
.crop {
  position: absolute;
  inset: 0;
  touch-action: none;
}
.draw {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
  pointer-events: none;
}
.dim {
  fill: rgba(0, 0, 0, 0.55);
}
.border {
  fill: none;
}
.border.under {
  stroke: rgba(0, 0, 0, 0.6);
  stroke-width: 3;
}
.border.over {
  stroke: var(--on-canvas);
  stroke-width: 1;
}
.thirds .under {
  stroke: rgba(0, 0, 0, 0.35);
  stroke-width: 2;
}
.thirds .over {
  stroke: var(--on-canvas);
  stroke-opacity: 0.55;
  stroke-width: 0.5;
}
.grip {
  fill: var(--on-canvas);
  stroke: rgba(0, 0, 0, 0.7);
  stroke-width: 1;
}
.plate {
  position: absolute;
  padding: var(--s-2) var(--s-4);
  font-size: var(--fs-xs);
  color: var(--on-canvas);
  background: rgba(0, 0, 0, 0.6);
  border-radius: var(--r);
  pointer-events: none;
  white-space: nowrap;
}
@media (prefers-reduced-transparency: reduce) {
  .plate {
    background: #000;
  }
}
</style>
