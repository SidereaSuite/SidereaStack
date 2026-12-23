<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { t } from "../../i18n";
import { state as app } from "../../state";
import Icon from "../../components/Icon.vue";
import * as api from "../api";
import { afterMarquee, distanceFromWorseEdge, handleTop, limitText, markerPath, nearest, plotOf, pointsIn, shapeOf, valueAt, xOf, yOf, type Rect } from "../logic/chart";
import { analyze, excludeBeyond, selectUrls, setLimit, setPlotWidth, stepLimit } from "../state";

// The night chart (Swift `NightChartView`): one mark per light over the time of the night, colour and shape per comparison group, the
// marked ones orange, the left-out ones hollow, the reference in a square ring. A drag selects, the handle on the plot's left edge sets a
// limit line, and the frames beyond it can be left out in one go. No chart library: the marks are SVG, and the same data is a text for
// screen readers (the summary, and each mark by the arrow keys).
const PALETTE = ["var(--frame-flat)", "var(--frame-dark)", "var(--frame-bias)", "var(--frame-light)", "var(--icon)"];
const MARKER = 4;
const WARNING = "var(--warning)";

const root = ref<HTMLElement | null>(null);
const size = ref({ width: 600, height: 180 });
let observer: ResizeObserver | undefined;
onMounted(() => {
  if (!root.value) return;
  const measure = (): void => {
    if (!root.value) return;
    size.value = { width: root.value.clientWidth, height: root.value.clientHeight };
    setPlotWidth(plot.value.width);
  };
  measure();
  observer = new ResizeObserver(measure);
  observer.observe(root.value);
});
onBeforeUnmount(() => observer?.disconnect());

const chart = computed(() => analyze.chart);
const hasDates = computed(() => (chart.value?.labels ?? []).some((label) => label.date !== null));
// The text size setting scales the label rows around the plot.
const factor = computed(() => app.textSize / 100);
const plot = computed(() => plotOf(size.value.width, size.value.height, hasDates.value, factor.value));
const selected = computed(() => analyze.selection.urls);
const limitY = computed(() => (chart.value && analyze.limit !== null ? yOf(plot.value, chart.value, analyze.limit) : null));
const colour = (series: number): string => PALETTE[series % PALETTE.length];

const marks = computed(() =>
  (chart.value?.points ?? []).map((point) => ({
    point,
    x: xOf(plot.value, chart.value!, point.x),
    y: yOf(plot.value, chart.value!, point.value),
    // A frame left out is its group's shape hollow; a marked one an orange diamond; the rest the group's shape.
    path: markerPath(point.marked && !point.excluded ? "diamond" : shapeOf(point.series), xOf(plot.value, chart.value!, point.x), yOf(plot.value, chart.value!, point.value), MARKER),
    colour: point.marked ? WARNING : colour(point.series),
  })),
);
const handleY = computed(() => (chart.value ? handleTop(plot.value, chart.value.higherIsBetter, limitY.value) : 0));
const limitLabel = (value: number): string => limitText(analyze.metric, value);
const order = computed(() => [...(chart.value?.points ?? [])].sort((a, b) => a.x - b.x));

// MARK: Pointer

const marquee = ref<Rect | null>(null);
const limitDrag = ref(false);

function local(event: PointerEvent): { x: number; y: number } {
  const box = root.value?.getBoundingClientRect();
  return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) };
}
function onDown(event: PointerEvent): void {
  if (!chart.value || event.button !== 0) return;
  (event.currentTarget as Element).setPointerCapture(event.pointerId);
  const at = local(event);
  marquee.value = { x1: at.x, y1: at.y, x2: at.x, y2: at.y };
}
function onMove(event: PointerEvent): void {
  if (marquee.value) {
    const at = local(event);
    marquee.value = { ...marquee.value, x2: at.x, y2: at.y };
  }
}
function onUp(event: PointerEvent): void {
  const current = marquee.value;
  marquee.value = null;
  if (!current || !chart.value) return;
  const additive = event.shiftKey || event.metaKey || event.ctrlKey;
  const moved = Math.abs(current.x2 - current.x1) > 3 || Math.abs(current.y2 - current.y1) > 3;
  const inside = moved ? pointsIn(plot.value, chart.value, current) : [nearest(plot.value, chart.value, current.x1, current.y1)?.url].filter((url): url is string => url !== undefined);
  selectUrls([...afterMarquee(selected.value, inside, additive)]);
}

async function dragLimit(event: PointerEvent): Promise<void> {
  if (!limitDrag.value || !chart.value) return;
  const y = local(event).y;
  const clamped = Math.min(plot.value.top + plot.value.height, Math.max(plot.value.top, y));
  const value = await api.limitDrag(analyze.metric, analyze.limit ?? valueAt(plot.value, chart.value, clamped), distanceFromWorseEdge(plot.value, chart.value, clamped));
  await setLimit(value);
}
function startLimit(event: PointerEvent): void {
  event.stopPropagation();
  (event.currentTarget as Element).setPointerCapture(event.pointerId);
  limitDrag.value = true;
  void dragLimit(event);
}
const endLimit = (): void => {
  limitDrag.value = false;
};
function onLimitKey(event: KeyboardEvent): void {
  if (event.key === "ArrowUp" || event.key === "ArrowDown") {
    event.preventDefault();
    const up = event.key === "ArrowUp";
    void stepLimit(chart.value?.higherIsBetter ? up : !up);
  } else if (event.key === "Delete" || event.key === "Backspace" || event.key === "Escape") {
    event.preventDefault();
    void setLimit(null);
  }
}

// MARK: Keyboard

const cursor = ref<number | null>(null);
const spoken = ref("");
function onKey(event: KeyboardEvent): void {
  if (order.value.length === 0) return;
  if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
    event.preventDefault();
    const next = cursor.value === null ? (event.key === "ArrowRight" ? 0 : order.value.length - 1) : Math.min(order.value.length - 1, Math.max(0, cursor.value + (event.key === "ArrowRight" ? 1 : -1)));
    cursor.value = next;
    spoken.value = `${order.value[next].name}, ${order.value[next].spoken}`;
  } else if ((event.key === "Enter" || event.key === " ") && cursor.value !== null) {
    event.preventDefault();
    const url = order.value[cursor.value].url;
    const next = new Set(event.shiftKey ? selected.value : []);
    if (event.shiftKey && next.has(url)) next.delete(url);
    else next.add(url);
    selectUrls([...next]);
  } else if (event.key === "Escape") {
    cursor.value = null;
  }
}
const cursorUrl = computed(() => (cursor.value === null ? null : (order.value[cursor.value]?.url ?? null)));

const labelAnchor = (alignment: string): string => (alignment === "leading" ? "start" : alignment === "trailing" ? "end" : "middle");
const legend = computed(() => chart.value?.series ?? []);
const beyondCount = computed(() => analyze.beyond.length);
const limitHelp = computed(() => t("Drag to set a limit: the frames beyond it can be left out of the stack. Double-click to remove it."));
</script>

<template>
  <section class="chart" :aria-label="t('Night chart of %@', analyze.chart?.title ?? '')">
    <div ref="root" class="plot" tabindex="0" role="group" :aria-label="t('Night chart of %@', chart?.title ?? '')" :aria-describedby="'night-chart-summary'" @keydown="onKey">
      <svg v-if="chart" class="svg" :width="size.width" :height="size.height" @pointerdown="onDown" @pointermove="onMove" @pointerup="onUp">
        <!-- y axis -->
        <g class="axis">
          <g v-for="tick in chart.ticks" :key="tick.value">
            <line :x1="plot.left" :x2="plot.left + plot.width" :y1="yOf(plot, chart, tick.value)" :y2="yOf(plot, chart, tick.value)" class="grid" />
            <text :x="plot.left - 6" :y="yOf(plot, chart, tick.value)" class="tick" text-anchor="end" dominant-baseline="middle">{{ tick.text }}</text>
          </g>
        </g>
        <text :transform="`translate(${11 * factor} ${plot.top + plot.height / 2}) rotate(-90)`" class="tick" text-anchor="middle">{{ chart.title }}</text>
        <!-- nights and breaks in the time axis -->
        <g v-for="(gap, index) in chart.gaps" :key="`gap-${index}`" aria-hidden="true">
          <rect :x="xOf(plot, chart, gap[0])" :y="plot.top" :width="Math.max(2, xOf(plot, chart, gap[1]) - xOf(plot, chart, gap[0]))" :height="plot.height" class="gap" />
          <!-- the double slash "⫽" of the Swift chart, drawn: the glyph is missing from many fonts -->
          <path :d="`M${(xOf(plot, chart, gap[0]) + xOf(plot, chart, gap[1])) / 2 - 3} ${plot.top + plot.height - 3}l3 -8M${(xOf(plot, chart, gap[0]) + xOf(plot, chart, gap[1])) / 2 + 1} ${plot.top + plot.height - 3}l3 -8`" class="slash" />
        </g>
        <g v-for="(segment, index) in chart.segments" :key="`segment-${index}`">
          <line :x1="xOf(plot, chart, segment.start)" :x2="xOf(plot, chart, segment.start)" :y1="plot.top" :y2="plot.top + plot.height" class="session" />
          <text :x="xOf(plot, chart, segment.start) + 2" :y="plot.top - 5 * factor" class="tick"><title>{{ segment.title }}</title>{{ segment.title }}</text>
        </g>
        <g v-for="label in chart.labels" :key="`label-${label.x}`" class="axis">
          <line :x1="xOf(plot, chart, label.x)" :x2="xOf(plot, chart, label.x)" :y1="plot.top + plot.height" :y2="plot.top + plot.height + 4" class="grid" />
          <text :x="xOf(plot, chart, label.x)" :y="plot.top + plot.height + 15 * factor" class="tick" :text-anchor="labelAnchor(label.alignment)">{{ label.time }}</text>
          <text v-if="label.date" :x="xOf(plot, chart, label.x)" :y="plot.top + plot.height + 27 * factor" class="tick date" :text-anchor="labelAnchor(label.alignment)">{{ label.date }}</text>
        </g>
        <!-- limit line and the part beyond it -->
        <g v-if="limitY !== null">
          <rect :x="plot.left" :y="chart.higherIsBetter ? limitY : plot.top" :width="plot.width" :height="chart.higherIsBetter ? plot.top + plot.height - limitY : limitY - plot.top" class="shade" />
          <line :x1="plot.left" :x2="plot.left + plot.width" :y1="limitY" :y2="limitY" class="limit" />
        </g>
        <!-- the marks -->
        <g v-for="mark in marks" :key="mark.point.url">
          <rect v-if="mark.point.reference" :x="mark.x - 6" :y="mark.y - 6" width="12" height="12" rx="2" class="ring" />
          <circle v-if="selected.has(mark.point.url)" :cx="mark.x" :cy="mark.y" r="7.25" class="select" />
          <circle v-if="cursorUrl === mark.point.url" :cx="mark.x" :cy="mark.y" r="11" class="cursor" />
          <path :d="mark.path" :fill="mark.point.excluded ? 'none' : mark.colour" :stroke="mark.point.excluded ? mark.colour : 'none'" stroke-width="1.5" />
          <text v-if="mark.point.reference" :x="mark.x" :y="mark.y - 12" class="tick reference" text-anchor="middle">{{ t("Reference") }}</text>
          <title>{{ mark.point.name }}, {{ mark.point.spoken }}</title>
        </g>
        <rect v-if="marquee" :x="Math.min(marquee.x1, marquee.x2)" :y="Math.min(marquee.y1, marquee.y2)" :width="Math.abs(marquee.x2 - marquee.x1)" :height="Math.abs(marquee.y2 - marquee.y1)" class="marquee" />
      </svg>
      <!-- the limit handle rests just inside the plot's left edge, on the better side of the line -->
      <div
        v-if="chart"
        class="handle"
        :class="{ idle: analyze.limit === null }"
        :style="{ left: plot.left + 2 + 'px', top: handleY + 'px' }"
        role="slider"
        tabindex="0"
        :aria-label="t('Limit line')"
        :aria-valuetext="analyze.limit === null ? t('Not set') : limitLabel(analyze.limit)"
        :aria-orientation="'vertical'"
        :title="limitHelp"
        @pointerdown="startLimit"
        @pointermove="dragLimit"
        @pointerup="endLimit"
        @dblclick="setLimit(null)"
        @keydown="onLimitKey"
      >
        <Icon v-if="analyze.limit === null" name="chevd" size="9px" :style="chart.higherIsBetter ? { transform: 'rotate(180deg)' } : undefined" />
        <span v-else>{{ limitLabel(analyze.limit) }}</span>
      </div>
      <p v-if="!chart || chart.points.length === 0" class="empty" role="status">{{ t("No measured lights with a capture time yet.") }}</p>
    </div>
    <footer class="legend">
      <span v-for="(title, index) in legend" :key="title" class="key">
        <svg width="12" height="12" aria-hidden="true"><path :d="markerPath(shapeOf(index), 6, 6, 4)" :fill="colour(index)" /></svg>{{ title }}
      </span>
      <span class="grow"></span>
      <span class="key"><svg width="12" height="12" aria-hidden="true"><path :d="markerPath('diamond', 6, 6, 4)" :fill="WARNING" /></svg>{{ t("Marked") }}</span>
      <span class="key"><svg width="12" height="12" aria-hidden="true"><path :d="markerPath('circle', 6, 6, 4)" fill="none" stroke="var(--muted)" stroke-width="1.5" /></svg>{{ t("Excluded") }}</span>
      <span v-if="chart?.points.some((point) => point.reference)" class="key"><svg width="14" height="14" aria-hidden="true"><rect x="2" y="2" width="10" height="10" rx="2" fill="none" stroke="var(--accent)" stroke-width="1.5" /></svg>{{ t("Reference") }}</span>
      <span v-if="chart?.showsCameraClock" class="note">{{ t("† Camera clock") }}</span>
      <span v-if="chart?.unvaluedText" class="note">{{ chart.unvaluedText }}</span>
      <span v-if="chart?.undatedText" class="note">{{ chart.undatedText }}</span>
      <button v-if="beyondCount > 0" type="button" class="btn" @click="excludeBeyond()">{{ t("Exclude %lld Beyond Limit", beyondCount) }}</button>
    </footer>
    <p id="night-chart-summary" class="sr">{{ chart?.summary }}</p>
    <p class="sr" role="status" aria-live="polite">{{ spoken }}</p>
  </section>
</template>

<style scoped>
.chart {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  background: var(--panel);
}
.plot {
  position: relative;
  flex: 1;
  min-height: 0;
  outline-offset: calc(-1 * var(--focus-w));
}
.svg {
  display: block;
  user-select: none;
  -webkit-user-select: none;
  touch-action: none;
}
.grid {
  stroke: var(--line);
  stroke-width: var(--hairline);
}
.tick {
  fill: var(--muted);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}
.slash {
  fill: none;
  stroke: var(--muted);
  stroke-width: 1.2;
  stroke-linecap: round;
}
.gap {
  fill: var(--line);
  opacity: 0.3;
}
.session {
  stroke: var(--line);
  stroke-width: var(--hairline);
  stroke-dasharray: 3 3;
}
.reference {
  fill: var(--accent);
}
.shade {
  fill: var(--accent);
  opacity: 0.1;
}
.limit {
  stroke: var(--accent);
  stroke-width: 1;
}
.ring {
  fill: none;
  stroke: var(--accent);
  stroke-width: 2;
}
.select {
  fill: none;
  stroke: var(--text);
  stroke-width: 1.5;
}
.cursor {
  fill: none;
  stroke: var(--accent);
  stroke-width: 2;
  stroke-dasharray: 3 2;
}
.marquee {
  fill: var(--accent);
  fill-opacity: 0.15;
  stroke: var(--accent);
  stroke-width: var(--hairline);
}
.handle {
  position: absolute;
  width: 54px;
  height: 16px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--r);
  background: var(--accent);
  color: var(--on-accent);
  font-size: var(--fs-xs);
  cursor: ns-resize;
  touch-action: none;
  user-select: none;
}
.handle.idle {
  opacity: 0.5;
}
.handle:focus-visible,
.handle:hover {
  opacity: 1;
}
.empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0;
  color: var(--muted);
  pointer-events: none;
}
.legend {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--s-12);
  padding: var(--s-4) var(--s-12);
  border-top: var(--hairline) solid var(--line);
  font-size: var(--fs-s);
  color: var(--muted);
}
.key {
  display: flex;
  align-items: center;
  gap: var(--s-4);
}
.note {
  color: var(--muted);
}
.grow {
  flex: 1;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
  margin: 0;
}
</style>
