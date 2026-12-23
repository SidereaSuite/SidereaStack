<script setup lang="ts">
import { useId } from "vue";
import { t } from "../i18n";
import { formatNumber, sliderPosition, valueAtPosition, type ParameterScale } from "../logic/parameters";

// A slider and a number field over `min...max`: the slider position follows the scale (a logarithmic one for values that span orders of
// magnitude), the field always shows the real value.
const props = withDefaults(defineProps<{ label: string; modelValue: number; min: number; max: number; scale?: ParameterScale; unit?: string }>(), {
  scale: "linear",
  unit: "",
});
const emit = defineEmits<{ "update:modelValue": [value: number] }>();

const id = useId();
const SLIDER_STEPS = 1000;

function onSlider(event: Event): void {
  const position = Number((event.target as HTMLInputElement).value) / SLIDER_STEPS;
  emit("update:modelValue", valueAtPosition(position, props.min, props.max, props.scale));
}

function onField(event: Event): void {
  const typed = Number((event.target as HTMLInputElement).value);
  if (Number.isFinite(typed)) emit("update:modelValue", Math.min(Math.max(typed, props.min), props.max));
}
</script>

<template>
  <div class="row">
    <label :for="id">{{ label }}</label>
    <input
      :id="id"
      class="slider"
      type="range"
      min="0"
      :max="SLIDER_STEPS"
      :value="Math.round(sliderPosition(modelValue, min, max, scale) * SLIDER_STEPS)"
      @input="onSlider"
    />
    <input class="field mono" type="text" inputmode="decimal" :aria-label="t('%@ value', label)" :value="formatNumber(modelValue, min, max)" @change="onField" />
  </div>
</template>

<style scoped>
.row {
  display: grid;
  grid-template-columns: 1fr auto;
  grid-template-areas: "label field" "slider slider";
  align-items: center;
  gap: var(--s-4) var(--s-8);
}
label {
  grid-area: label;
  color: var(--muted);
}
.slider {
  grid-area: slider;
  width: 100%;
  accent-color: var(--accent);
}
.field {
  grid-area: field;
  width: var(--w-num);
  height: var(--h-field);
  text-align: right;
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  padding: 0 var(--s-6);
  user-select: text;
}
</style>
