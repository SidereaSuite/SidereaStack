<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { gridWidth, tileSize, type SquareTileGrid } from "../logic/squareTileGrid";
import { state } from "../state";

// The square tiles of the tool panel: `columns` per row, each tile as wide as the panel allows, at most `maxSize` (the rules of
// `SquareTileGrid`, the same in the Swift app and the Windows one). The grid is no wider than its tiles, the rest of the panel stays free.
const props = defineProps<{ columns: number; label: string }>();

const outer = ref<HTMLElement | null>(null);
const width = ref(0);
let observer: ResizeObserver | undefined;
onMounted(() => {
  const el = outer.value;
  if (!el) return;
  observer = new ResizeObserver(([entry]) => {
    if (entry) width.value = entry.contentRect.width;
  });
  observer.observe(el);
});
onBeforeUnmount(() => observer?.disconnect());

// The tile limit and the gap scale with the Text Size setting like the other lengths.
const rules = computed<SquareTileGrid>(() => ({ columns: props.columns, spacing: 6, maxSize: (96 * state.textSize) / 100 }));
const tile = computed(() => tileSize(rules.value, width.value));
const style = computed(() => ({
  "--tile": `${tile.value}px`,
  "--columns": String(props.columns),
  width: `${gridWidth(rules.value, tile.value)}px`,
}));
</script>

<template>
  <div ref="outer" class="outer">
    <div class="grid" role="group" :aria-label="label" :style="style"><slot /></div>
  </div>
</template>

<style scoped>
.outer {
  width: 100%;
}
.grid {
  display: grid;
  grid-template-columns: repeat(var(--columns), var(--tile));
  grid-auto-rows: var(--tile);
  gap: var(--s-6);
}
</style>
