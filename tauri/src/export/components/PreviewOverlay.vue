<script setup lang="ts">
import { computed, ref } from "vue";
import { t } from "../../i18n";
import { exportStep, pushOverlay } from "../state";
import { movedPlacement, neighbourBlock, replaceBlock, screenOffset, isText } from "../logic/overlay";
import type { Placement } from "../types";

// Over the preview's picture: the blocks of the overlay can be picked up and moved, and the selected one is outlined (Swift
// `ExportPreviewOverlayLayer`). Dragging changes a block's margins, never its anchor. The rectangles are the preview picture's own layout,
// scaled to the shown size; the outline follows the block at once, the picture catches up a moment later when the preview is drawn again.
// Keyboard: the arrow keys move the selected block by 0.1 % of the picture's height (Shift: 1 %), Tab and Shift-Tab select the next and
// the previous block and leave the preview after the last one.
const props = defineProps<{ width: number; height: number }>();

const FINE = 0.1;
const COARSE = 1;
const HIT = 4;

const layout = computed(() => exportStep.layout);
const scale = computed(() => (layout.value && layout.value.canvasWidth > 0 ? props.width / layout.value.canvasWidth : 1));
const overlay = computed(() => exportStep.overlay?.overlay ?? null);
const blockOf = (id: string) => overlay.value?.blocks.find((block) => block.id === id) ?? null;

/** The rectangle of a block in shown pixels: where the picture drew it, shifted by the move that is not drawn yet. */
function outline(id: string): { x: number; y: number; width: number; height: number } | null {
  const frame = layout.value?.frames.find((entry) => entry.id === id);
  if (!frame || !layout.value) return null;
  const now = blockOf(id)?.placement;
  const then = exportStep.previewPlacements[id];
  const offset = now && then ? screenOffset(now, then) : { x: 0, y: 0 };
  const perPercent = layout.value.image.height / 100;
  return { x: (frame.x + offset.x * perPercent) * scale.value, y: (frame.y + offset.y * perPercent) * scale.value, width: frame.width * scale.value, height: frame.height * scale.value };
}

const frames = computed(() => (layout.value?.frames ?? []).map((frame) => ({ id: frame.id, rect: outline(frame.id) })).filter((entry): entry is { id: string; rect: NonNullable<ReturnType<typeof outline>> } => entry.rect !== null));
const selected = computed(() => frames.value.find((entry) => entry.id === exportStep.selectedBlock) ?? null);

/** The topmost block under a point (the later ones are drawn on top), with a few pixels of slack. */
function blockAt(x: number, y: number): string | null {
  for (let index = frames.value.length - 1; index >= 0; index--) {
    const { id, rect } = frames.value[index];
    if (x >= rect.x - HIT && x <= rect.x + rect.width + HIT && y >= rect.y - HIT && y <= rect.y + rect.height + HIT) return id;
  }
  return null;
}

// MARK: Mouse

const root = ref<HTMLElement | null>(null);
const drag = ref<{ id: string; start: Placement; x: number; y: number } | null>(null);
const hovered = ref<string | null>(null);

const local = (event: PointerEvent): { x: number; y: number } => {
  const box = root.value?.getBoundingClientRect();
  return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) };
};
function onDown(event: PointerEvent): void {
  const at = local(event);
  const id = blockAt(at.x, at.y);
  root.value?.focus();
  if (id === null) {
    exportStep.selectedBlock = null;
    return;
  }
  const block = blockOf(id);
  if (!block) return;
  (event.currentTarget as Element).setPointerCapture(event.pointerId);
  exportStep.selectedBlock = id;
  drag.value = { id, start: block.placement, x: at.x, y: at.y };
}
function onMove(event: PointerEvent): void {
  const at = local(event);
  if (!drag.value || !layout.value || !overlay.value) {
    hovered.value = blockAt(at.x, at.y);
    return;
  }
  // Pixels on the screen to percent of the picture's height.
  const unit = (layout.value.image.height * scale.value) / 100;
  if (unit <= 0) return;
  const block = blockOf(drag.value.id);
  if (!block) return;
  const placement = movedPlacement(drag.value.start, (at.x - drag.value.x) / unit, (at.y - drag.value.y) / unit);
  void pushOverlay(replaceBlock(overlay.value, { ...block, placement }));
}
const onUp = (): void => {
  drag.value = null;
};

// MARK: Keyboard

function nudge(right: number, down: number): boolean {
  const id = exportStep.selectedBlock;
  const block = id ? blockOf(id) : null;
  if (!block || !overlay.value) return false;
  void pushOverlay(replaceBlock(overlay.value, { ...block, placement: movedPlacement(block.placement, right, down) }));
  return true;
}
function onKey(event: KeyboardEvent): void {
  const step = event.shiftKey ? COARSE : FINE;
  let handled = false;
  switch (event.key) {
    case "ArrowLeft":
      handled = nudge(-step, 0);
      break;
    case "ArrowRight":
      handled = nudge(step, 0);
      break;
    case "ArrowUp":
      handled = nudge(0, -step);
      break;
    case "ArrowDown":
      handled = nudge(0, step);
      break;
    case "Tab": {
      const next = overlay.value ? neighbourBlock(overlay.value, exportStep.selectedBlock, !event.shiftKey) : null;
      if (next !== null) {
        exportStep.selectedBlock = next;
        handled = true;
      }
      break;
    }
    default:
      return;
  }
  if (handled) event.preventDefault();
}

const margins = (placement: Placement): string => {
  const format = (value: number): string => new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 }).format(value);
  return `${format(placement.marginX)} %, ${format(placement.marginY)} %`;
};
const value = computed(() => {
  const block = exportStep.selectedBlock ? blockOf(exportStep.selectedBlock) : null;
  if (!block) return t("No block selected");
  if (!isText(block)) return t("Logo block selected, margins %@", margins(block.placement));
  const first = block.content.text._0.text.split("\n").find((line) => line.length > 0) ?? "";
  return t("Text block %@ selected, margins %@", first, margins(block.placement));
});
</script>

<template>
  <div
    ref="root"
    class="layer"
    :class="{ grab: hovered !== null && drag === null, grabbing: drag !== null }"
    :style="{ width: width + 'px', height: height + 'px' }"
    tabindex="0"
    role="application"
    :aria-label="t('Overlay blocks on the preview')"
    :aria-roledescription="t('Overlay blocks on the preview')"
    :aria-description="t('Moves the selected block with the arrow keys. Tab selects the next block.')"
    :title="value"
    @pointerdown="onDown"
    @pointermove="onMove"
    @pointerup="onUp"
    @pointercancel="onUp"
    @pointerleave="hovered = null"
    @keydown="onKey"
  >
    <svg v-if="selected" class="outline" :width="width" :height="height" aria-hidden="true">
      <rect :x="selected.rect.x" :y="selected.rect.y" :width="selected.rect.width" :height="selected.rect.height" class="halo" />
      <rect :x="selected.rect.x" :y="selected.rect.y" :width="selected.rect.width" :height="selected.rect.height" class="line" />
    </svg>
    <span class="sr" role="status" aria-live="polite">{{ value }}</span>
  </div>
</template>

<style scoped>
.layer {
  position: absolute;
  inset: 0;
  touch-action: none;
  outline-offset: calc(-1 * var(--focus-w));
}
.layer.grab {
  cursor: grab;
}
.layer.grabbing {
  cursor: grabbing;
}
.outline {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.halo {
  fill: none;
  stroke: rgba(0, 0, 0, 0.5);
  stroke-width: 3;
}
.line {
  fill: none;
  stroke: var(--accent);
  stroke-width: 1.5;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
</style>
