<script setup lang="ts">
import { t } from "../i18n";
import { computed } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import * as api from "../api";
import type { ImportedSpectralCurve } from "../logic/parameters";
import { state } from "../state";

// A curve over the wavelength that the user imports from a file (`wavelength,value` lines): the quantum efficiency of a sensor or the
// transmission of a filter. The window reads the file through Rust, the module never does; the samples are stored with the step.
const props = defineProps<{ modelValue: ImportedSpectralCurve | null }>();
const emit = defineEmits<{ "update:modelValue": [value: ImportedSpectralCurve | null] }>();

async function importCurve(): Promise<void> {
  const chosen = await open({ multiple: false, directory: false, filters: [{ name: t("Spectral curve"), extensions: ["csv", "txt"] }] });
  if (typeof chosen !== "string") return;
  try {
    emit("update:modelValue", (await api.importSpectralCurve(chosen)).spectralCurve);
  } catch (error) {
    state.notice = api.errorText(error);
  }
}

const WIDTH = 200;
const HEIGHT = 60;
const path = computed(() => {
  const samples = props.modelValue?.samples ?? [];
  const first = samples[0];
  const last = samples[samples.length - 1];
  if (!first || !last || last[0] === first[0]) return "";
  const top = Math.max(...samples.map((sample) => sample[1]), Number.EPSILON);
  return samples
    .map(([nanometres, value], index) => {
      const x = ((nanometres - first[0]) / (last[0] - first[0])) * WIDTH;
      const y = HEIGHT - (value / top) * HEIGHT;
      return `${index === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`;
    })
    .join(" ");
});
const range = computed(() => {
  const samples = props.modelValue?.samples;
  return samples && samples.length > 0 ? `${samples[0]?.[0]}–${samples[samples.length - 1]?.[0]} nm` : "";
});
</script>

<template>
  <div class="spectral">
    <div v-if="modelValue" class="curve">
      <svg :viewBox="`0 0 ${WIDTH} ${HEIGHT}`" preserveAspectRatio="none" role="img" :aria-label="t('Spectral curve %@', modelValue.name)">
        <path :d="path" />
      </svg>
      <span class="caption">{{ modelValue.name }}, {{ range }}</span>
    </div>
    <span v-else class="caption">{{ t("No curve imported") }}</span>
    <div class="actions">
      <button class="btn" @click="importCurve()">{{ t("Import…") }}</button>
      <button class="btn" :disabled="!modelValue" @click="emit('update:modelValue', null)">{{ t("Remove") }}</button>
    </div>
  </div>
</template>

<style scoped>
.spectral {
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
}
svg {
  display: block;
  width: 100%;
  height: calc(var(--h-row) * 2);
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
path {
  fill: none;
  stroke: var(--accent);
  stroke-width: 1.5;
  vector-effect: non-scaling-stroke;
}
.caption {
  color: var(--muted);
  font-size: var(--fs-s);
}
.actions {
  display: flex;
  gap: var(--s-4);
}
</style>
