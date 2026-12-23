<script setup lang="ts">
import { t } from "../i18n";
import { computed } from "vue";
import { channelColor, columnsPath, markerX, plotMaximum } from "../logic/histogram";
import type { HistogramLine } from "../logic/parameters";
import { state } from "../state";

// The histogram of the open image with a line for every level the open module names (shadows, midtones, highlights): the app does not
// know which module it is, the parameter descriptors say which parameter is which level. Channels add up (plus-lighter), as in the
// Swift Stretch window; the axis is logarithmic, so the sky background does not flatten everything else.
defineProps<{ lines: HistogramLine[] }>();

const WIDTH = 256;
const HEIGHT = 100;

const channels = computed(() => state.histogram ?? []);
const maximum = computed(() => plotMaximum(channels.value));
const paths = computed(() => channels.value.map((columns) => columnsPath(columns, maximum.value, WIDTH, HEIGHT)));
const dash = (marker: HistogramLine["marker"]): string | undefined => (marker === "midtones" ? "3 3" : undefined);
const tint = (line: HistogramLine): string =>
  line.channel === "red" ? "var(--ch-r)" : line.channel === "green" ? "var(--ch-g)" : line.channel === "blue" ? "var(--ch-b)" : "var(--muted)";
</script>

<template>
  <svg class="histogram" :viewBox="`0 0 ${WIDTH} ${HEIGHT}`" preserveAspectRatio="none" role="img" :aria-label="t('Histogram of the image')">
    <path v-for="(path, index) in paths" :key="index" class="channel" :d="path" :fill="channelColor(index, channels.length)" :stroke="channelColor(index, channels.length)" />
    <line
      v-for="line in lines"
      :key="`${line.marker}-${line.channel}`"
      class="marker"
      :x1="markerX(line.value, WIDTH)"
      :x2="markerX(line.value, WIDTH)"
      y1="0"
      :y2="HEIGHT"
      :stroke="tint(line)"
      :stroke-dasharray="dash(line.marker)"
    />
  </svg>
</template>

<style scoped>
.histogram {
  display: block;
  flex: none;
  width: 100%;
  height: calc(var(--h-row) * 3);
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
.channel {
  fill-opacity: 0.4;
  stroke-opacity: 0.9;
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
  mix-blend-mode: plus-lighter;
}
.marker {
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}
</style>
