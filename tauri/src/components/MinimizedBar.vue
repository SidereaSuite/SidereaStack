<script setup lang="ts">
import { t } from "../i18n";
import { computed, ref, watch } from "vue";
import * as api from "../api";
import { activeLayout, minimizedWindows } from "../logic/canvas";
import { fitView, renderRequest } from "../logic/viewport";
import { closeWindow, restoreWindow, state } from "../state";

// The strip below the surface that holds the minimized windows of the shown desktop: a chip with a 28 x 18 thumbnail and the name. A click
// brings the window back, the middle button closes it.
const minimized = computed(() => minimizedWindows(activeLayout(state.canvas)));
const THUMBNAIL = { w: 28, h: 18 };
const canvases = ref<Record<string, HTMLCanvasElement | null>>({});

async function draw(id: string): Promise<void> {
  const win = state.windows[id];
  const target = canvases.value[id];
  if (!win || !target) return;
  const dpr = window.devicePixelRatio || 1;
  const view = fitView(THUMBNAIL, { w: win.doc.width, h: win.doc.height }, dpr, 0);
  const request = renderRequest(view, THUMBNAIL, dpr);
  try {
    const rgba = await api.renderView(id, { generation: win.doc.generation, ...request });
    target.width = request.outW;
    target.height = request.outH;
    target.getContext("2d")?.putImageData(new ImageData(rgba, request.outW, request.outH), 0, 0);
  } catch {
    // A window that closed meanwhile has no thumbnail.
  }
}

watch(
  () => minimized.value.map((window) => `${window.id}/${state.windows[window.id]?.revision}`).join(","),
  () => void Promise.resolve().then(() => minimized.value.forEach((window) => void draw(window.id))),
  { flush: "post", immediate: true },
);
</script>

<template>
  <nav v-if="minimized.length > 0" class="bar" :aria-label="t('Minimized windows')">
    <button
      v-for="window in minimized"
      :key="window.id"
      class="chip"
      :title="t('Restore %@', state.windows[window.id]?.doc.name ?? '')"
      @click="restoreWindow(window.id)"
      @auxclick.middle.prevent="closeWindow(window.id)"
    >
      <canvas :ref="(el) => (canvases[window.id] = el as HTMLCanvasElement | null)" class="thumb"></canvas>
      <span class="name">{{ state.windows[window.id]?.doc.name }}</span>
    </button>
  </nav>
</template>

<style scoped>
.bar {
  flex: none;
  height: var(--s-32);
  display: flex;
  align-items: center;
  gap: var(--s-8);
  padding: 0 var(--s-8);
  background: var(--chrome);
  border-top: var(--hairline) solid var(--line);
}
.chip {
  height: 24px;
  display: inline-flex;
  align-items: center;
  gap: var(--s-6);
  padding: 0 var(--s-6);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  background: var(--field);
  color: var(--text);
  font-size: var(--fs-s);
}
.chip:hover {
  background: var(--raised-h);
}
.thumb {
  width: 28px;
  height: 18px;
  background: var(--canvas);
  border-radius: 2px; /* carbon-ok: thumbnail corner, meant to be nearly square */
}
.name {
  max-width: 160px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
