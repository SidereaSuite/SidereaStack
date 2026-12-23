<script setup lang="ts">
import { t, decimalText } from "../i18n";
import { computed, ref } from "vue";
import * as api from "../api";
import {
  applyingPreset, curvePath, identityCurve, insertingPointAtInput, movingPoint, pointIndexNear, removingPoint, resetting, steppingPoint, valueAt, withPivot,
  type CurveChannel, type Preset, type ToneCurve, type ToneCurveSet,
} from "../logic/curves";

// The curve editor of a curve parameter (Swift: `CurveEditor`): the points of one curve, dragged with the pointer or the arrow keys.
// Click on the curve adds a point, double click on a point or Delete removes it. The maths (hit, insert, move, delete) is `logic/curves.ts`.
const props = defineProps<{ modelValue: ToneCurveSet; perChannel: boolean }>();
const emit = defineEmits<{ "update:modelValue": [value: ToneCurveSet] }>();

const channel = ref<CurveChannel>("master");
const active = computed<CurveChannel>(() => (props.perChannel ? channel.value : "master"));
const curve = computed<ToneCurve>(() => props.modelValue[active.value]);
const plot = ref<HTMLElement | null>(null);
const dragging = ref<number | null>(null);
const selected = ref<number | null>(null);

const HIT_RADIUS = 0.04;
const TINTS: Record<CurveChannel, string> = { master: "var(--accent)", red: "var(--ch-r)", green: "var(--ch-g)", blue: "var(--ch-b)" };
const CHANNELS: { id: CurveChannel; label: string }[] = [
  { id: "master", label: "RGB" },
  { id: "red", label: "R" },
  { id: "green", label: "G" },
  { id: "blue", label: "B" },
];

function update(next: ToneCurve | null): void {
  if (next) emit("update:modelValue", { ...props.modelValue, [active.value]: next });
}

/** The pointer in curve units: x to the right, y up, both 0...1. */
function unitPoint(event: PointerEvent): { x: number; y: number } {
  const rect = plot.value?.getBoundingClientRect();
  if (!rect || rect.width === 0 || rect.height === 0) return { x: 0, y: 0 };
  return { x: (event.clientX - rect.left) / rect.width, y: 1 - (event.clientY - rect.top) / rect.height };
}

function onPointerDown(event: PointerEvent): void {
  const { x, y } = unitPoint(event);
  const hit = pointIndexNear(curve.value, x, y, HIT_RADIUS);
  if (hit >= 0) {
    dragging.value = hit;
    selected.value = hit;
  } else if (Math.abs(y - valueAt(curve.value, x)) <= HIT_RADIUS) {
    const inserted = insertingPointAtInput(curve.value, x);
    if (!inserted) return;
    update(inserted.curve);
    dragging.value = inserted.index;
    selected.value = inserted.index;
  } else return;
  plot.value?.setPointerCapture(event.pointerId);
}

function onPointerMove(event: PointerEvent): void {
  if (dragging.value === null) return;
  const { x, y } = unitPoint(event);
  update(movingPoint(curve.value, dragging.value, x, y));
}

function onPointerUp(event: PointerEvent): void {
  dragging.value = null;
  if (plot.value?.hasPointerCapture(event.pointerId)) plot.value.releasePointerCapture(event.pointerId);
}

function onDoubleClick(event: MouseEvent): void {
  const rect = plot.value?.getBoundingClientRect();
  if (!rect) return;
  const x = (event.clientX - rect.left) / rect.width;
  const y = 1 - (event.clientY - rect.top) / rect.height;
  const hit = pointIndexNear(curve.value, x, y, HIT_RADIUS);
  if (hit >= 0) update(removingPoint(curve.value, hit));
}

function onKey(event: KeyboardEvent, index: number): void {
  const step = event.shiftKey ? 0.1 : 0.01;
  const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] };
  const move = moves[event.key];
  if (move) {
    event.preventDefault();
    update(steppingPoint(curve.value, index, move[0], move[1]));
  } else if (event.key === "Delete" || event.key === "Backspace") {
    event.preventDefault();
    update(removingPoint(curve.value, index));
  }
}

function preset(strength: Preset): void {
  emit("update:modelValue", applyingPreset(props.modelValue, strength));
}

/** Rebuilds the curves around the level where the image's background ends. */
async function automaticPivot(): Promise<void> {
  const pivot = await api.autoCurvePivot();
  if (pivot !== null) emit("update:modelValue", withPivot(props.modelValue, pivot));
}

const path = computed(() => curvePath(curve.value, 100, 100));
const reset = (): void => emit("update:modelValue", resetting(props.modelValue, active.value));
const isIdentityCurve = computed(() => JSON.stringify(curve.value) === JSON.stringify(identityCurve()));
</script>

<template>
  <div class="editor">
    <div v-if="perChannel" class="seg" role="group" :aria-label="t('curves.channel')">
      <button v-for="entry in CHANNELS" :key="entry.id" :class="{ on: channel === entry.id }" @click="channel = entry.id">{{ entry.label }}</button>
    </div>
    <div
      ref="plot"
      class="plot"
      role="group"
      :aria-label="t('curves.plot')"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @dblclick="onDoubleClick"
    >
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        <g class="grid">
          <line v-for="at in [25, 50, 75]" :key="`v${at}`" :x1="at" :x2="at" y1="0" y2="100" />
          <line v-for="at in [25, 50, 75]" :key="`h${at}`" x1="0" x2="100" :y1="at" :y2="at" />
        </g>
        <line class="diagonal" x1="0" y1="100" x2="100" y2="0" />
        <line class="pivot" :x1="modelValue.pivot * 100" :x2="modelValue.pivot * 100" y1="0" y2="100" />
        <path class="curve" :d="path" :stroke="TINTS[active]" />
      </svg>
      <button
        v-for="(point, index) in curve.points"
        :key="index"
        class="handle"
        :class="{ on: selected === index }"
        :style="{ left: `${point.x * 100}%`, top: `${(1 - point.y) * 100}%`, borderColor: TINTS[active] }"
        :aria-label="t('Point %lld: input %@, output %@', index + 1, decimalText(point.x, 3), decimalText(point.y, 3))"
        @focus="selected = index"
        @keydown="onKey($event, index)"
      ></button>
    </div>
    <div class="actions">
      <button class="btn" @click="preset('light')">{{ t("curves.preset.light") }}</button>
      <button class="btn" @click="preset('medium')">{{ t("curves.preset.medium") }}</button>
      <button class="btn" @click="preset('strong')">{{ t("curves.preset.strong") }}</button>
      <button class="btn" :title="t('Turn the curves around the level where the background of the image ends')" @click="automaticPivot()">{{ t("curves.pivot.auto") }}</button>
      <button class="btn" :disabled="isIdentityCurve" @click="reset()">{{ t("curves.reset") }}</button>
    </div>
  </div>
</template>

<style scoped>
.editor {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
.plot {
  position: relative;
  flex: none;
  width: 100%;
  aspect-ratio: 1;
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  touch-action: none;
}
svg {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
.grid line {
  stroke: var(--line);
  stroke-width: 0.5;
  vector-effect: non-scaling-stroke;
}
.diagonal,
.pivot {
  stroke: var(--muted);
  stroke-width: 1;
  stroke-dasharray: 3 3;
  vector-effect: non-scaling-stroke;
  opacity: 0.6;
}
.curve {
  fill: none;
  stroke-width: 1.5;
  vector-effect: non-scaling-stroke;
}
.handle {
  position: absolute;
  width: 9px;
  height: 9px;
  padding: 0;
  transform: translate(-50%, -50%);
  background: var(--panel);
  border: var(--tile-border) solid var(--accent);
  border-radius: 50%;
}
.handle.on {
  background: currentColor;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-4);
}
</style>
