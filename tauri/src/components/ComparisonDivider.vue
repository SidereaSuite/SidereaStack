<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import * as api from "../api";
import { t } from "../i18n";
import { comparisonView, KEY_STEP } from "../logic/comparison";
import { state } from "../state";

// The before/after divider over the image of the active window while its live preview runs (SIDEREA-113): a line with a handle and a badge
// on each side. Where it stands, how far it may go and what a key or a drag does to it come from `comparison_split.rs` through the `split_*`
// commands; this draws what they answer. Dragging only moves the divider, the image below is not touched and no new preview starts.
const props = defineProps<{ windowId: string }>();
const emit = defineEmits<{ line: [x: number | null] }>();

/** The handle's width in points; a divider carried to the window's edge stays this far inside it. */
const HANDLE = 28;

const win = computed(() => state.windows[props.windowId]);
/** The divider's place as a fraction of the image width; known once Rust has made it. */
const fraction = ref<number | null>(null);
const layout = ref<api.SplitLayout | null>(null);
const currentBadge = ref<HTMLElement | null>(null);
const previewBadge = ref<HTMLElement | null>(null);
const currentFits = ref(false);
const previewFits = ref(false);

onMounted(async () => {
  fraction.value = await api.splitStart();
});

let latest = 0;

/** Places the divider for the view as it is now; one answer at a time, the newest request wins. */
async function refresh(): Promise<void> {
  const token = ++latest;
  const w = win.value;
  const at = fraction.value;
  if (!w || at === null || w.box.w <= 0 || w.box.h <= 0) return;
  const view = comparisonView(w.view, w.box, { w: w.doc.width, h: w.doc.height }, w.dpr);
  // Zoomed in, its place may lie outside the window: it then follows the window's edge.
  const kept = await api.splitKeepVisible(at, w.box.w, w.doc.width, view.magnification, view.centerX, HANDLE);
  if (token !== latest) return;
  if (kept !== at) {
    fraction.value = kept;
    return;
  }
  const placed = await api.splitLayout(w.box.w, w.box.h, w.doc.width, w.doc.height, view.magnification, view.centerX, view.centerY, at);
  if (token !== latest) return;
  layout.value = placed;
  emit("line", placed.lineX);
  await nextTick();
  currentFits.value = (currentBadge.value?.offsetWidth ?? Infinity) <= placed.currentWidth;
  previewFits.value = (previewBadge.value?.offsetWidth ?? Infinity) <= placed.previewWidth;
}

watch(
  () => [fraction.value, win.value?.view.scale, win.value?.view.x, win.value?.view.y, win.value?.box.w, win.value?.box.h, win.value?.dpr, win.value?.doc.width, win.value?.doc.height],
  () => void refresh(),
  { flush: "post" },
);

// ---- drag and keys ------------------------------------------------------------------------------------------------------

let grab: { pointer: number; x: number; fraction: number } | null = null;
const dragging = ref(false);
let moveToken = 0;

function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0 || fraction.value === null) return;
  // The image below neither pans nor changes its window.
  event.stopPropagation();
  event.preventDefault();
  grab = { pointer: event.pointerId, x: event.clientX, fraction: fraction.value };
  dragging.value = true;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  (event.currentTarget as HTMLElement).focus();
}

async function onPointerMove(event: PointerEvent): Promise<void> {
  if (!grab || grab.pointer !== event.pointerId || !layout.value) return;
  event.stopPropagation();
  const token = ++moveToken;
  const moved = await api.splitDragged(grab.fraction, event.clientX - grab.x, layout.value.scaledImageWidth);
  if (token === moveToken) fraction.value = moved;
}

function onPointerUp(event: PointerEvent): void {
  if (!grab || grab.pointer !== event.pointerId) return;
  grab = null;
  dragging.value = false;
  const target = event.currentTarget as HTMLElement;
  if (target.hasPointerCapture(event.pointerId)) target.releasePointerCapture(event.pointerId);
}

async function onKeyDown(event: KeyboardEvent): Promise<void> {
  if (event.altKey || event.ctrlKey || event.metaKey || fraction.value === null) return;
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  event.preventDefault();
  event.stopPropagation();
  const moved = await api.splitMoved(fraction.value, event.key === "ArrowLeft" ? -KEY_STEP : KEY_STEP);
  fraction.value = moved;
}

const percent = computed(() => Math.round((fraction.value ?? 0) * 100));
const placement = computed(() => {
  const l = layout.value;
  const w = win.value;
  if (!l || !w) return null;
  return {
    line: { left: `${l.lineX}px`, top: `${l.visibleTop}px`, height: `${l.visibleHeight}px` },
    current: { left: `${l.currentLeft}px`, top: `${l.visibleTop}px` },
    preview: { right: `${w.box.w - (l.previewLeft + l.previewWidth)}px`, top: `${l.visibleTop}px` },
  };
});
</script>

<template>
  <div v-if="placement && layout" class="split" :style="{ '--handle': `${HANDLE}px` }">
    <span ref="currentBadge" class="badge" :class="{ hidden: !currentFits }" :style="placement.current" aria-hidden="true">{{ t("Current") }}</span>
    <span ref="previewBadge" class="badge" :class="{ hidden: !previewFits }" :style="placement.preview" aria-hidden="true">{{ t("Preview") }}</span>
    <div
      v-if="layout.isLineVisible"
      class="hit"
      :class="{ dragging }"
      :style="placement.line"
      role="slider"
      tabindex="0"
      :aria-label="t('Comparison Divider')"
      aria-orientation="horizontal"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="percent"
      :aria-valuetext="`${percent} %`"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @dblclick.stop
      @keydown="onKeyDown"
    >
      <span class="line"></span>
      <span class="handle" aria-hidden="true">
        <svg viewBox="0 0 16 8" width="16" height="8"><path d="M5 0 0 4l5 4zM11 0l5 4-5 4z" fill="currentColor" /></svg>
      </span>
    </div>
  </div>
</template>

<style scoped>
.split {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
}
/* A badge sits on a canvas plate at the top of its own side and does not move with the divider; it is gone when its side is narrower. */
.badge {
  position: absolute;
  margin: var(--s-12);
  padding: var(--s-4) var(--s-8);
  white-space: nowrap;
  font-size: var(--fs-xs);
  color: var(--on-canvas);
  background: var(--canvas-chrome);
  border: var(--hairline) solid var(--canvas-line);
  border-radius: var(--r-l);
}
.badge.hidden {
  visibility: hidden;
}
.hit {
  position: absolute;
  width: calc(var(--s-16) + var(--s-4));
  transform: translateX(-50%);
  display: grid;
  place-items: center;
  pointer-events: auto;
  cursor: col-resize;
  touch-action: none;
}
.hit:focus-visible {
  outline: var(--focus-w) solid var(--accent);
  outline-offset: var(--focus-offset);
}
.line {
  position: absolute;
  top: 0;
  bottom: 0;
  width: var(--s-2);
  background: var(--accent);
}
.handle {
  position: relative;
  width: var(--handle);
  height: var(--handle);
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--accent);
  color: var(--on-accent);
}
</style>
