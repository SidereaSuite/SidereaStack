<script setup lang="ts">
import { computed } from "vue";
import { iconUrl } from "../assets/iconFiles";

// A single-colour icon of the Swift app's icon set (16 grid, 1.5 stroke): the SVG is the mask, `currentColor` the paint.
const props = withDefaults(defineProps<{ name: string; size?: string }>(), { size: "var(--icon-size)" });

const style = computed(() => {
  const url = iconUrl(props.name);
  return { "--icon-mask": url ? `url("${url}")` : "none", "--icon-box": props.size, "--icon-visibility": url ? "visible" : "hidden" };
});
</script>

<template>
  <span class="icon" :style="style" aria-hidden="true"></span>
</template>

<style scoped>
.icon {
  display: inline-block;
  flex: none;
  width: var(--icon-box);
  height: var(--icon-box);
  background: currentColor;
  /* A name without a file draws nothing rather than a solid square. */
  visibility: var(--icon-visibility, visible);
  -webkit-mask: var(--icon-mask) center / contain no-repeat;
  mask: var(--icon-mask) center / contain no-repeat;
}
</style>
