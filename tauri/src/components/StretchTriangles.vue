<script setup lang="ts">
import { computed, ref } from "vue";
import { t } from "../i18n";
import type { HistogramMarker } from "../logic/parameters";
import type { StretchHandle } from "../logic/stretchControls";
import { inRange, LARGE_STEP, levelAtX, levelX, pickHandle, SMALL_STEP } from "../logic/stretchPlot";

// The tone strip under the input plot (a gradient from black to white over the visible part of the value range) and the triangles that move
// the markers: shadows, midtones, highlights (Swift: `StretchTriangleSliders`). One drag covers the strip and picks the triangle nearest to
// where it starts, so triangles that overlap stay separable; each triangle is also a focusable slider that takes the arrow keys.
const props = defineProps<{
  handles: StretchHandle[];
  range: [number, number];
  /** The shown channel's name ("Red") for the spoken label, null for the linked set. */
  channelName: string | null;
}>();
const emit = defineEmits<{ move: [marker: HistogramMarker, level: number] }>();

/** How far from a triangle's centre a press still takes hold of it, in CSS pixels. */
const REACH = 12;

const strip = ref<HTMLElement | null>(null);
/** The triangle being dragged and the distance between its centre and the pointer when the drag began, so it does not jump. */
let drag: { id: string; offset: number } | null = null;

const width = (): number => strip.value?.clientWidth ?? 0;
const positionOf = (event: PointerEvent): number => event.clientX - (strip.value?.getBoundingClientRect().left ?? 0);

const items = computed(() =>
  props.handles.map((handle) => ({
    handle,
    fraction: levelX(handle.level, props.range, 1),
    visible: inRange(handle.level, props.range),
    spoken: props.channelName ? t("%@, %@", handle.label, props.channelName) : handle.label,
  })),
);

/** The gray of the strip at the ends of the visible range: the canvas (black end) mixed towards the knob (white end). */
const gradient = computed(() => {
  const tone = (level: number): string => `color-mix(in srgb, var(--knob) ${Math.round(Math.min(Math.max(level, 0), 1) * 100)}%, var(--canvas))`;
  return `linear-gradient(to right, ${tone(props.range[0])}, ${tone(props.range[1])})`;
});

function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0) return;
  const picked = pickHandle(props.handles, props.range, positionOf(event), width(), REACH);
  if (!picked) return;
  drag = picked;
  strip.value?.setPointerCapture(event.pointerId);
  strip.value?.querySelector<HTMLElement>(`[data-id="${CSS.escape(picked.id)}"]`)?.focus();
  event.preventDefault();
}

function onPointerMove(event: PointerEvent): void {
  if (!drag) return;
  const handle = props.handles.find((candidate) => candidate.id === drag?.id);
  if (handle) emit("move", handle.marker, levelAtX(positionOf(event) + drag.offset, props.range, width()));
}

function onPointerUp(event: PointerEvent): void {
  drag = null;
  if (strip.value?.hasPointerCapture(event.pointerId)) strip.value.releasePointerCapture(event.pointerId);
}

function onKey(event: KeyboardEvent, handle: StretchHandle): void {
  const direction = event.key === "ArrowRight" || event.key === "ArrowUp" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowDown" ? -1 : 0;
  if (direction === 0) return;
  event.preventDefault();
  emit("move", handle.marker, handle.level + direction * (event.shiftKey ? LARGE_STEP : SMALL_STEP));
}
</script>

<template>
  <div
    ref="strip"
    class="strip"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
  >
    <div class="tone" :style="{ background: gradient }" aria-hidden="true"></div>
    <div
      v-for="item in items"
      :key="item.handle.id"
      class="triangle"
      :class="[item.handle.marker, { edge: !item.visible }]"
      :style="{ left: `${item.fraction * 100}%` }"
      :data-id="item.handle.id"
      role="slider"
      tabindex="0"
      :aria-label="item.spoken"
      aria-valuemin="0"
      aria-valuemax="1"
      :aria-valuenow="item.handle.level"
      :aria-valuetext="item.handle.level.toFixed(4)"
      :aria-description="t('Adjustable. The arrow keys move it in small steps, Shift with an arrow key in large ones.')"
      @keydown="onKey($event, item.handle)"
    ></div>
  </div>
</template>

<style scoped>
.strip {
  position: relative;
  flex: none;
  height: calc(var(--h-field) * 0.5 + var(--s-12) + var(--s-2));
  touch-action: none;
  cursor: ew-resize;
}
.tone {
  height: calc(var(--h-field) * 0.5);
  border-radius: var(--r);
  border: var(--hairline) solid var(--line);
}
/* An upward triangle under the strip: shadows are black, midtones gray, highlights light, like the tones they mark. The triangle is the
   clipped ::before; the outline is a drop shadow of the wrapper, which the clip-path would cut off on the shape itself. */
.triangle {
  --tone: var(--text);
  position: absolute;
  top: calc(var(--h-field) * 0.5 + var(--s-2));
  width: var(--s-12);
  height: var(--s-12);
  transform: translateX(-50%);
  filter: drop-shadow(0 0 1px var(--line-strong));
}
.triangle::before {
  content: "";
  display: block;
  width: 100%;
  height: 100%;
  clip-path: polygon(50% 0, 100% 100%, 0 100%);
  background: var(--tone);
}
.triangle.shadows {
  --tone: var(--canvas);
}
.triangle.midtones {
  --tone: var(--muted);
}
.triangle.highlights {
  --tone: var(--text);
}
/* A marker outside the visible range sits at the edge of the strip, dimmed, as a sign that it is there (it cannot be picked up). */
.triangle.edge {
  opacity: 0.4;
}
.triangle:focus-visible {
  outline: none;
  --tone: var(--accent);
  filter: drop-shadow(0 0 2px var(--accent));
}
</style>
