<script setup lang="ts">
import { computed } from "vue";
import { cpuReading, formatSize, formatZoom, isHighLoad, memoryText } from "../logic/format";
import { crosshairReadoutText, crosshairSpokenText } from "../logic/crosshair";
import { t } from "../i18n";
import { state } from "../state";
import DesktopSwitcher from "./DesktopSwitcher.vue";

// `start`: the start screen is up; desktops, zoom and pixel values belong to the workspace and stay hidden.
const props = defineProps<{ start: boolean }>();

// The status bar: the file and its size on the left, then CPU load and memory of the app (the number of cores in brackets says what 100 %
// stands for), the notice of the last action, and at the right the zoom and the values under the pointer, or else under the keyboard crosshair.
// Only the crosshair's values are in a live region: a screen reader reads them when the crosshair moves, not with every move of the pointer.
const file = computed(() => (state.doc ? `${state.doc.name}  ${formatSize(state.doc.width, state.doc.height, state.doc.channels)}` : t("No image")));
const readout = computed(() => {
  const r = state.readout ?? state.crosshairReadout;
  return r ? crosshairReadoutText(r) : "";
});
const crosshairSpoken = computed(() => (state.crosshairReadout ? crosshairSpokenText(state.crosshairReadout) : ""));
const cores = computed(() => state.usage?.cores ?? 1);
const cpu = computed(() => cpuReading(state.usage?.cpuPercent ?? null, cores.value) ?? "—");
const high = computed(() => isHighLoad(state.usage?.cpuPercent ?? null, cores.value));
const memory = computed(() => (state.usage?.memoryBytes != null ? memoryText(state.usage.memoryBytes) : "—"));
</script>

<template>
  <footer class="status">
    <span class="file">{{ props.start ? "" : file }}</span>
    <span v-if="state.settings.showResourceUsage" class="item" :class="{ high }" :title="t('CPU load of Siderea Stack as a share of all %lld processor cores. 100 %% means every core is fully busy.', cores)">
      {{ t("CPU (%lld)", cores) }} <span class="mono value">{{ cpu }}</span>
    </span>
    <span v-if="state.settings.showResourceUsage" class="item" :title="t('Memory Siderea Stack currently holds.')">RAM <span class="mono value">{{ memory }}</span></span>
    <span v-if="state.notice || state.session?.lastError" class="notice" role="status">{{ state.notice ?? state.session?.lastError }}</span>
    <span v-else-if="state.busy || state.session?.running" class="notice" role="status">{{ t("Working…") }}</span>
    <span v-else class="notice"></span>
    <template v-if="!props.start">
    <span class="mono zoom">{{ state.doc ? formatZoom(state.view.scale) : "" }}</span>
    <span class="readout mono" aria-live="off">{{ readout }}</span>
    <!-- What the crosshair marks, for a screen reader; the line above is the same for the eye. -->
    <span class="visually-hidden" role="status" aria-live="polite" aria-atomic="true">{{ crosshairSpoken }}</span>
    <DesktopSwitcher />
    </template>
  </footer>
</template>

<style scoped>
.status {
  height: var(--status);
  display: flex;
  align-items: center;
  gap: var(--s-12);
  padding: 0 var(--s-12);
  background: var(--chrome);
  border-top: var(--hairline) solid var(--line);
  color: var(--muted);
  font-size: var(--fs-s);
  white-space: nowrap;
}
.file {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.item.high {
  color: var(--warning);
}
.value {
  color: var(--text);
  white-space: pre;
}
.item.high .value {
  color: inherit;
}
.readout {
  white-space: pre;
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.notice {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--text);
}
</style>
