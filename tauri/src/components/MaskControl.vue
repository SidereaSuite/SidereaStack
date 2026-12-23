<script setup lang="ts">
import { computed } from "vue";
import {
  BRUSH_OPACITY, BRUSH_SIZE, GROWTH_RANGE, isPainted, MASK_KINDS, SOFTNESS_RANGE, usesStars, type MaskKind,
} from "../logic/mask";
import { clearMask, fillMask, redoPaint, setBrush, setMask, setPaintMode, undoPaint, state } from "../state";
import { t } from "../i18n";
import NumberControl from "./NumberControl.vue";

// The mask choice of the open module: the step changes the image only where the mask is (`StepMask`). Shown for every module that takes a
// mask. The star kinds add two sliders, the painted kinds the paint tools (SIDEREA-167): the strokes go to the session core, the image
// view only reports the pointer. A painted mask has an undo of its own, apart from the history of the image.
const paint = computed(() => state.session?.paint);
</script>

<template>
  <section class="mask" :aria-label="t('Mask')">
    <div class="line">
      <label for="mask-kind">{{ t("Mask") }}</label>
      <select id="mask-kind" class="menu" :value="state.mask.kind" @change="setMask({ ...state.mask, kind: ($event.target as HTMLSelectElement).value as MaskKind })">
        <option v-for="entry in MASK_KINDS" :key="entry.kind" :value="entry.kind">{{ t(entry.label) }}</option>
      </select>
    </div>
    <p class="hint">{{ t("mask.help") }}</p>
    <div v-if="isPainted(state.mask.kind)" class="line">
      <label for="show-mask">{{ t("Show Mask") }}</label>
      <input id="show-mask" type="checkbox" v-model="state.showMask" />
    </div>
    <template v-if="isPainted(state.mask.kind)">
      <div class="line">
        <label for="paint-mode">{{ t("Paint on Image") }}</label>
        <input id="paint-mode" type="checkbox" :checked="state.paintMode" @change="setPaintMode(($event.target as HTMLInputElement).checked)" />
      </div>
      <div class="seg" role="group" :aria-label="t('Brush')">
        <button :class="{ on: state.brush.mode === 'paint' }" @click="setBrush({ ...state.brush, mode: 'paint' })">{{ t("Brush") }}</button>
        <button :class="{ on: state.brush.mode === 'erase' }" @click="setBrush({ ...state.brush, mode: 'erase' })">{{ t("Eraser") }}</button>
      </div>
      <NumberControl :label="t('Size (pixels)')" :model-value="state.brush.size" :min="BRUSH_SIZE.min" :max="BRUSH_SIZE.max" scale="logarithmic" @update:model-value="setBrush({ ...state.brush, size: $event })" />
      <NumberControl :label="t('Hardness')" :model-value="state.brush.hardness" :min="0" :max="1" @update:model-value="setBrush({ ...state.brush, hardness: $event })" />
      <NumberControl :label="t('Opacity')" :model-value="state.brush.opacity" :min="BRUSH_OPACITY.min" :max="BRUSH_OPACITY.max" @update:model-value="setBrush({ ...state.brush, opacity: $event })" />
      <div class="actions">
        <button class="btn" :disabled="!paint?.canUndo" :title="paint?.undoKind ? t('Undo %@', paint.undoKind) : ''" @click="undoPaint()">{{ t("Undo stroke") }}</button>
        <button class="btn" :disabled="!paint?.canRedo" :title="paint?.redoKind ? t('Redo %@', paint.redoKind) : ''" @click="redoPaint()">{{ t("Redo stroke") }}</button>
        <button class="btn" :title="t('mask.clear.help')" @click="clearMask()">{{ t("Clear Mask") }}</button>
        <button class="btn" :title="t('mask.fill.help')" @click="fillMask()">{{ t("Fill Mask") }}</button>
      </div>
    </template>
    <template v-if="usesStars(state.mask.kind)">
      <NumberControl :label="t('Mask growth (pixels)')" :model-value="state.mask.growth" :min="GROWTH_RANGE.min" :max="GROWTH_RANGE.max" @update:model-value="setMask({ ...state.mask, growth: $event })" />
      <NumberControl :label="t('Softness')" :model-value="state.mask.softness" :min="SOFTNESS_RANGE.min" :max="SOFTNESS_RANGE.max" @update:model-value="setMask({ ...state.mask, softness: $event })" />
    </template>
  </section>
</template>

<style scoped>
.mask {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding-top: var(--s-8);
  border-top: var(--hairline) solid var(--line);
}
.line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-8);
}
.menu {
  height: var(--h-field);
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
}
.hint {
  margin: 0;
  color: var(--muted);
  font-size: var(--fs-s);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-4);
}
</style>
