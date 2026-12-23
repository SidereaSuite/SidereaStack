<script setup lang="ts">
import { computed } from "vue";
import { axisTicks } from "../logic/stretchPlot";

// The values under a plot: five ticks over the visible range, with as many decimals as the zoom needs to tell them apart.
const props = defineProps<{ range: [number, number] }>();
const ticks = computed(() => axisTicks(props.range));
</script>

<template>
  <div class="axis mono" aria-hidden="true">
    <span v-for="(tick, index) in ticks" :key="index" :class="{ first: index === 0, last: index === ticks.length - 1 }" :style="{ left: `${tick.fraction * 100}%` }">{{ tick.text }}</span>
  </div>
</template>

<style scoped>
.axis {
  position: relative;
  flex: none;
  height: calc(var(--fs-xs) * var(--lh));
  font-size: var(--fs-xs);
  color: var(--muted);
}
span {
  position: absolute;
  top: 0;
  transform: translateX(-50%);
  white-space: nowrap;
}
span.first {
  transform: none;
}
span.last {
  transform: translateX(-100%);
}
</style>
