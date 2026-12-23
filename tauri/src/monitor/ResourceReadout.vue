<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { t } from "../i18n";
import { monitorSample } from "../stack/api";
import type { Reading } from "../stack/types";
import { startSampling } from "./sampler";

// CPU, memory and the free space of the disk the project is on (SIDEREA-259; the Swift app's `Monitor` and status bar). It samples every two
// seconds while it is on screen and the window is visible, and not otherwise. The CPU is the share of all cores, as in the status bar.
const reading = ref<Reading | null>(null);
let stop: (() => void) | undefined;
onMounted(() => (stop = startSampling(monitorSample, (next) => (reading.value = next))));
onBeforeUnmount(() => stop?.());

const cpu = computed(() => reading.value?.cpuText ?? "–");
const memory = computed(() => reading.value?.memoryText ?? "–");
const disk = computed(() => reading.value?.diskText ?? "–");
const cores = computed(() => reading.value?.cores ?? 0);
</script>

<template>
  <div class="readout" role="group" :aria-label="t('Resource usage')">
    <span class="item" :class="{ high: reading?.isHigh }" :title="t('CPU load of Siderea Stack as a share of all %lld processor cores. 100 %% means every core is fully busy.', cores)">
      {{ t("CPU (%lld)", cores) }} <span class="mono value">{{ cpu }}</span>
    </span>
    <span class="item" :title="t('Memory Siderea Stack currently holds.')">RAM <span class="mono value">{{ memory }}</span></span>
    <span class="item" :title="t('Free disk space where the project is.')">{{ t("Disk") }} <span class="mono value">{{ disk }}</span></span>
  </div>
</template>

<style scoped>
.readout {
  display: flex;
  gap: var(--s-12);
  color: var(--muted);
  white-space: nowrap;
}
.item.high {
  color: var(--warning);
}
.value {
  color: var(--text);
  min-width: 4ch;
  display: inline-block;
  text-align: right;
}
.item.high .value {
  color: inherit;
}
</style>
