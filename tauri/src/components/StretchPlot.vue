<script setup lang="ts">
import { computed } from "vue";
import { t } from "../i18n";
import type { MarkerLevel } from "../logic/stretchControls";
import { columnsArea, columnsLine, curveLine, inRange, levelX, pan, plotPeak, rangeOf, zoomX, zoomY, type StretchViewport } from "../logic/stretchPlot";

// A large histogram of the Stretch panel (Swift: `StretchHistogramPlot`): the visible part of the value range with a grid, the channel curves,
// optionally the transfer curve and the marker lines. The same component draws the output plot (no curve) and the input plot (curve,
// markers). The wheel zooms x around the pointer, Option and the wheel zooms y, sideways scrolling pans; all of it goes through `viewport`.
// Channels add up (plus-lighter), as in the Swift window, and the y axis follows the LOG/LIN setting.
const props = defineProps<{
  /** The columns of every shown channel, `null` while there is nothing to draw. */
  columns: number[][] | null;
  /** One tint per entry of `columns`. */
  tints: string[];
  viewport: StretchViewport;
  markers?: MarkerLevel[];
  /** The transfer curve's outputs (0...1) over the visible range, drawn over the histogram. */
  curve?: number[] | null;
  /** Said instead of the histogram while there is nothing to draw (no image, still measuring, no preview). */
  emptyText: string | null;
  label: string;
  /** The text a screen reader gets besides the label: the scale and, for the input plot, where the markers stand. */
  spoken: string;
  /** Shows the LOG/LIN switch. */
  scaleSwitch?: boolean;
  isLog: boolean;
}>();
const emit = defineEmits<{ "update:viewport": [viewport: StretchViewport]; toggleScale: [] }>();

const WIDTH = 300;
const HEIGHT = 100;

const range = computed(() => rangeOf(props.viewport));
const peak = computed(() => plotPeak(props.columns ?? []));
const drawn = computed(() =>
  (props.columns ?? []).map((columns, index) => ({
    line: columnsLine(columns, peak.value, props.viewport.yZoom, WIDTH, HEIGHT),
    area: columnsArea(columns, peak.value, props.viewport.yZoom, WIDTH, HEIGHT),
    tint: props.tints[index] ?? "var(--accent)",
  })),
);
const markerLines = computed(() =>
  (props.markers ?? []).filter((marker) => inRange(marker.level, range.value)).map((marker) => ({ key: marker.marker, x: levelX(marker.level, range.value, WIDTH), dashed: marker.marker === "midtones" })),
);
const curvePath = computed(() => (props.curve ? curveLine(props.curve, WIDTH, HEIGHT) : ""));

function onWheel(event: WheelEvent): void {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  if (rect.width <= 0) return;
  if (Math.abs(event.deltaX) > Math.abs(event.deltaY)) {
    emit("update:viewport", pan(props.viewport, -event.deltaX / rect.width));
    return;
  }
  const factor = Math.exp(-event.deltaY * (event.deltaMode === 0 ? 0.005 : 0.1));
  emit("update:viewport", event.altKey ? zoomY(props.viewport, factor) : zoomX(props.viewport, factor, (event.clientX - rect.left) / rect.width));
}
</script>

<template>
  <div class="plot" @wheel.prevent="onWheel">
    <svg :viewBox="`0 0 ${WIDTH} ${HEIGHT}`" preserveAspectRatio="none" role="img" :aria-label="label" :aria-description="emptyText ?? spoken">
      <g class="grid">
        <template v-for="step in 3" :key="step">
          <line :x1="(WIDTH * step) / 4" :x2="(WIDTH * step) / 4" y1="0" :y2="HEIGHT" />
          <line x1="0" :x2="WIDTH" :y1="(HEIGHT * step) / 4" :y2="(HEIGHT * step) / 4" />
        </template>
      </g>
      <g class="channels">
        <template v-for="(channel, index) in drawn" :key="index">
          <path class="area" :d="channel.area" :fill="channel.tint" />
          <path class="outline" :d="channel.line" :stroke="channel.tint" />
        </template>
      </g>
      <path v-if="curvePath" class="curve" :d="curvePath" />
      <line v-for="line in markerLines" :key="line.key" class="marker" :x1="line.x" :x2="line.x" y1="0" :y2="HEIGHT" :stroke-dasharray="line.dashed ? '3 3' : undefined" />
    </svg>
    <p v-if="emptyText" class="empty">{{ emptyText }}</p>
    <button
      v-if="scaleSwitch"
      class="scale mono"
      :title="isLog ? t('Logarithmic y-axis — click for linear') : t('Linear y-axis — click for logarithmic')"
      :aria-label="isLog ? t('Logarithmic scale') : t('Linear scale')"
      @click="emit('toggleScale')"
    >
      {{ isLog ? t("LOG") : t("LIN") }}
    </button>
  </div>
</template>

<style scoped>
.plot {
  position: relative;
  flex: none;
  height: calc(var(--h-row) * 3);
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  overflow: hidden;
  touch-action: none;
}
svg {
  display: block;
  width: 100%;
  height: 100%;
}
.grid line {
  stroke: var(--line-strong);
  stroke-opacity: 0.25;
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}
.channels {
  mix-blend-mode: plus-lighter;
}
.area {
  fill-opacity: 0.35;
}
.outline {
  fill: none;
  stroke-opacity: 0.9;
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}
.curve {
  fill: none;
  stroke: var(--accent);
  stroke-width: 1.5;
  vector-effect: non-scaling-stroke;
}
.marker {
  stroke: var(--muted);
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}
.empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0;
  padding: var(--s-8);
  text-align: center;
  color: var(--muted);
  pointer-events: none;
}
.scale {
  position: absolute;
  top: var(--s-4);
  right: var(--s-4);
  padding: var(--s-2) var(--s-6);
  font-size: var(--fs-xs);
  color: var(--muted);
  background: var(--chrome);
  border: 0;
  border-radius: var(--r);
  opacity: 0.85;
}
</style>
