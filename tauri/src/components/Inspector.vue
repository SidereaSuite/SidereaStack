<script setup lang="ts">
import { computed } from "vue";
import { chosenWindow } from "../logic/imageParameters";
import { curvePerChannel, histogramLines, isShown, numberOf, type ParameterDescriptor, type ParameterValue } from "../logic/parameters";
import { t } from "../i18n";
import { moduleTopic } from "../logic/help";
import { applySelected, closeInspector, otherImageWindows, resetValues, selectedModule, setImage, setLivePreview, setShowsBefore, setValue, state } from "../state";
import CurveEditor from "./CurveEditor.vue";
import HelpButton from "./HelpButton.vue";
import HistogramView from "./HistogramView.vue";
import Icon from "./Icon.vue";
import MaskControl from "./MaskControl.vue";
import ModuleIcon from "./ModuleIcon.vue";
import NumberControl from "./NumberControl.vue";
import SpectralCurveControl from "./SpectralCurveControl.vue";
import StretchPanel from "./StretchPanel.vue";
import { isStretchModule } from "../logic/stretchControls";

// The inspector draws one control per parameter kind from the descriptors of the module (Rust: `stack_core::ParameterDescriptor`).
// It knows no module by name. Above the controls the histogram shows the levels the module names; below them the mask choice, for
// modules that take a mask.
const module = computed(() => selectedModule());
const shown = computed(() => (module.value?.parameters ?? []).filter((descriptor) => isShown(descriptor, state.values)));
const lines = computed(() => histogramLines(module.value?.parameters ?? [], state.values));
/** The stretch modules have the Stretch panel (SIDEREA-272) in place of the plain histogram and the list of controls. */
const isStretch = computed(() => (module.value ? isStretchModule(module.value) : false));

function chosen(descriptor: ParameterDescriptor): string {
  const value = state.values[descriptor.id];
  return value !== undefined && "choice" in value ? value.choice : "";
}

function toggled(descriptor: ParameterDescriptor): boolean {
  const value = state.values[descriptor.id];
  return value !== undefined && "toggle" in value && value.toggle;
}

function curveOf(descriptor: ParameterDescriptor) {
  const value = state.values[descriptor.id];
  return value !== undefined && "curve" in value ? value.curve : null;
}

function spectralOf(descriptor: ParameterDescriptor) {
  const value = state.values[descriptor.id];
  return value !== undefined && "spectralCurve" in value ? value.spectralCurve : null;
}

/** The other open images an image parameter can point at (every window but this one, in the order they were opened). */
const otherImages = computed(() => otherImageWindows());

/** The window an image parameter is on; none once it closed. */
const imageOf = (descriptor: ParameterDescriptor): string => chosenWindow(state.imageChoices, descriptor.id, otherImages.value);

const set = (descriptor: ParameterDescriptor, value: ParameterValue): void => setValue(descriptor.id, value);

const previewText = computed(() => {
  const preview = state.session?.preview;
  if (!preview) return "";
  if (preview.status === "failed") return preview.error ?? t("The preview failed.");
  return preview.status === "running" ? t("Previewing…") : "";
});
const hasPreview = computed(() => state.session?.preview.hasPicture === true);
</script>

<template>
  <section v-if="module" class="inspector" :aria-label="t('%@ settings', module.name)">
    <header>
      <ModuleIcon :name="module.icon" />
      <h2 :title="module.name">{{ module.name }}</h2>
      <HelpButton :topic="moduleTopic(module.id)" :label="t('Help for this module')" />
      <div class="seg" role="group" :aria-label="t('Compare')" :title="t('Show the image as it is or with the live preview')">
        <button :class="{ on: !state.session?.showsBefore }" :disabled="!hasPreview" @click="setShowsBefore(false)">{{ t("After") }}</button>
        <button :class="{ on: state.session?.showsBefore }" :disabled="!hasPreview" @click="setShowsBefore(true)">{{ t("Before") }}</button>
      </div>
      <button class="btn close" :aria-label="t('Close')" @click="closeInspector()">×</button>
    </header>
    <StretchPanel v-if="isStretch" :key="module.id" />
    <HistogramView v-else-if="lines.length > 0" :lines="lines" class="plot" />
    <div v-for="descriptor in isStretch ? [] : shown" :key="descriptor.id" class="param">
      <NumberControl
        v-if="descriptor.kind.type === 'number'"
        :label="descriptor.label"
        :model-value="numberOf(state.values, descriptor)"
        :min="descriptor.kind.min"
        :max="descriptor.kind.max"
        :scale="descriptor.kind.scale"
        @update:model-value="set(descriptor, { number: $event })"
      />
      <div v-else-if="descriptor.kind.type === 'choice'" class="line">
        <label :for="`p-${descriptor.id}`">{{ descriptor.label }}</label>
        <select :id="`p-${descriptor.id}`" class="menu" :value="chosen(descriptor)" @change="set(descriptor, { choice: ($event.target as HTMLSelectElement).value })">
          <option v-for="option in descriptor.kind.options" :key="option.id" :value="option.id">{{ option.label }}</option>
        </select>
      </div>
      <div v-else-if="descriptor.kind.type === 'toggle'" class="line">
        <label :for="`p-${descriptor.id}`">{{ descriptor.label }}</label>
        <input :id="`p-${descriptor.id}`" type="checkbox" :checked="toggled(descriptor)" @change="set(descriptor, { toggle: ($event.target as HTMLInputElement).checked })" />
      </div>
      <div v-else-if="descriptor.kind.type === 'curve'" class="stack">
        <span class="label">{{ descriptor.label }}</span>
        <CurveEditor
          v-if="curveOf(descriptor)"
          :model-value="curveOf(descriptor)!"
          :per-channel="curvePerChannel(descriptor, state.values)"
          @update:model-value="set(descriptor, { curve: $event })"
        />
      </div>
      <div v-else-if="descriptor.kind.type === 'spectralCurve'" class="stack">
        <span class="label">{{ descriptor.label }}</span>
        <SpectralCurveControl :model-value="spectralOf(descriptor)" @update:model-value="set(descriptor, { spectralCurve: $event })" />
      </div>
      <div v-else-if="descriptor.kind.type === 'image'" class="line">
        <label :for="`p-${descriptor.id}`">{{ descriptor.label }}</label>
        <select :id="`p-${descriptor.id}`" class="menu" :value="imageOf(descriptor)" @change="setImage(descriptor.id, ($event.target as HTMLSelectElement).value)">
          <option value="">{{ t("No image") }}</option>
          <option v-for="window in otherImages" :key="window.id" :value="window.id">{{ window.title }}</option>
        </select>
      </div>
    </div>
    <MaskControl v-if="module.supportsMask" />
    <p class="preview" :class="{ failed: state.session?.preview.status === 'failed' }" aria-live="polite">{{ previewText }}</p>
    <footer>
      <button class="btn" @click="resetValues()">{{ t("Reset") }}</button>
      <button
        class="btn live"
        :class="{ on: state.livePreview }"
        :title="t('Live Preview')"
        :aria-label="t('Live Preview')"
        :aria-pressed="state.livePreview"
        @click="setLivePreview(!state.livePreview)"
      ><Icon name="eye" /></button>
      <button class="btn primary apply" :disabled="state.busy" @click="applySelected()">{{ t("Apply") }}</button>
    </footer>
  </section>
</template>

<style scoped>
.inspector {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding: var(--s-12);
  background: var(--panel);
  overflow-y: auto;
  flex: 1;
  min-height: 0;
}
header {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  min-width: 0;
}
/* The name gives way (with an ellipsis, the full name is its tooltip) so the Before/After switch and the close button stay in the panel. */
h2 {
  flex: 1;
  min-width: 0;
  margin: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-l);
}
header .seg,
.close {
  flex: none;
}
header .seg button {
  padding: 0 var(--s-8);
}
.close {
  padding: 0 var(--s-8);
}
.param {
  display: flex;
  flex-direction: column;
}
.line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-8);
}
.line label,
.label {
  color: var(--muted);
}
.stack {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.menu {
  height: var(--h-field);
  max-width: 60%;
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
}
.preview {
  min-height: calc(var(--lh) * 1em);
  margin: 0;
  color: var(--muted);
  font-size: var(--fs-s);
}
.preview.failed {
  color: var(--danger);
}
footer {
  display: flex;
  gap: var(--s-8);
}
/* Reset and the Live Preview switch sit on the left, Apply on the right. */
.apply {
  margin-left: auto;
}
.live {
  display: grid;
  place-items: center;
  padding: 0 var(--s-8);
}
.live.on {
  background: var(--accent-soft);
  color: var(--accent-ink);
}
</style>
