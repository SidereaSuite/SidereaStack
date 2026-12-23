<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { activeLayout, visibleWindows } from "../logic/canvas";
import { imageAreaTheme } from "../logic/theme";
import { t } from "../i18n";
import { openDialog, setSurfaceSize, state } from "../state";
import ImageWindow from "./ImageWindow.vue";

// The dark surface the image windows lie on (`canvas` colour). It reports its size to Rust, which pulls every window back onto it, and draws
// the windows of the shown desktop back to front. Without a window it offers to open a file; a file that cannot be opened is said here.
const surface = ref<HTMLElement | null>(null);
const layout = computed(() => activeLayout(state.canvas));
const windows = computed(() => visibleWindows(layout.value));
const stackingOf = (id: string): number => layout.value.windows.findIndex((window) => window.id === id);
const empty = computed(() => Object.keys(state.windows).length === 0);

let observer: ResizeObserver | undefined;
onMounted(() => {
  const el = surface.value;
  if (!el) return;
  observer = new ResizeObserver(([entry]) => {
    if (entry) void setSurfaceSize(entry.contentRect.width, entry.contentRect.height);
  });
  observer.observe(el);
});
onBeforeUnmount(() => observer?.disconnect());
</script>

<template>
  <div ref="surface" class="surface" :data-theme="imageAreaTheme(state.appearance)" :class="{ dropping: state.dropping }" role="region" :aria-label="t('Image windows')">
    <ImageWindow v-for="window in windows" :key="window.id" :window="window" :stacking="stackingOf(window.id)" />

    <div v-if="state.loading" class="loading" role="progressbar" :aria-label="t('Opening')"></div>

    <div v-if="empty && !state.error && !state.loading" class="state">
      <p class="sentence">{{ t("Open or drop an image file") }}</p>
      <button class="btn primary" @click="openDialog()">{{ t("Open…") }}</button>
    </div>
    <div v-if="state.error" class="state" role="alert">
      <p class="sentence danger">{{ state.error }}</p>
      <button class="btn" @click="openDialog()">{{ t("Open another file…") }}</button>
    </div>
  </div>
</template>

<style scoped>
.surface {
  position: relative;
  overflow: hidden;
  background: var(--canvas);
  color: var(--on-canvas);
}
.surface.dropping {
  outline: var(--focus-w) solid var(--accent);
  outline-offset: calc(-1 * var(--focus-w));
}
.loading {
  position: absolute;
  left: 0;
  right: 0;
  top: 0;
  height: var(--s-2);
  z-index: 1000;
  background: var(--accent);
  animation: pulse 1s ease-in-out infinite;
}
@keyframes pulse {
  50% {
    opacity: 0.3;
  }
}
.state {
  position: absolute;
  inset: 0;
  z-index: 900;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--s-12);
  pointer-events: none;
}
.state .btn {
  pointer-events: auto;
}
.sentence {
  margin: 0;
  color: var(--on-canvas-muted);
  font-size: var(--fs-l);
}
.danger {
  color: var(--danger);
}
</style>
