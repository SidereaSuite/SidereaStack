<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { errorText } from "../../api";
import * as api from "../api";
import { DEFAULT_ZOOM, ZOOMS, chooseCorner, fit, markerBox, panelBox, panelSide, positionAt, type Box, type Corner } from "../logic/loupe";
import { PLACEMENTS, frames, rowAt, setPlacement, type Placement } from "../state";
import type { LoupePicture, Picture } from "../types";

// The preview of the selected frame with its loupe (Swift `FramePreviewPane`): a bar with the file name, the auto stretch and where the
// preview sits, the picture fitted into the rest, and a click on it opens a magnified view of that spot in a corner. Rust makes the pictures
// (and keeps the last few); this asks after a short rest so that moving through the table does not read a frame per row.
const READ_DELAY = 120;
const PREFETCH_DELAY = 500;
const HEADER = 26;

const READS = { none: "Select a frame to preview it.", many: "Select a single frame to preview it.", missing: "The file of this frame was not found." } as const;

const single = computed(() => {
  if (frames.selection.urls.size > 1) return { kind: "many" as const };
  const url = [...frames.selection.urls][0];
  if (!url) return { kind: "none" as const };
  const index = frames.selection.focus ?? frames.urls.indexOf(url);
  const row = rowAt(index);
  return { kind: row?.isMissing ? ("missing" as const) : ("frame" as const), url, name: row?.fileName ?? url.split(/[\\/]/).pop() ?? url };
});

const area = ref<HTMLElement | null>(null);
const areaSize = ref({ width: 0, height: 0 });
const canvas = ref<HTMLCanvasElement | null>(null);
const loupeCanvas = ref<HTMLCanvasElement | null>(null);
const picture = ref<Picture | null>(null);
const failure = ref<string | null>(null);
const loading = ref(false);
let observer: ResizeObserver | undefined;
let readTimer: number | undefined;
let prefetchTimer: number | undefined;
let readToken = 0;

const shown = computed<Box>(() => (picture.value ? fit(areaSize.value.width, areaSize.value.height, picture.value.width, picture.value.height) : { x: 0, y: 0, width: 0, height: 0 }));

function draw(target: HTMLCanvasElement | null, data: { width: number; height: number; rgba: Uint8ClampedArray }): void {
  if (!target) return;
  target.width = data.width;
  target.height = data.height;
  target.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(data.rgba), data.width, data.height), 0, 0);
}

async function read(url: string): Promise<void> {
  const token = ++readToken;
  loading.value = true;
  failure.value = null;
  try {
    const answer = await api.preview(url, frames.autoStretch);
    if (token !== readToken) return;
    picture.value = answer;
    await nextTick();
    draw(canvas.value, answer);
  } catch (error) {
    if (token !== readToken) return;
    picture.value = null;
    failure.value = errorText(error);
  } finally {
    if (token === readToken) loading.value = false;
  }
}

function schedule(): void {
  window.clearTimeout(readTimer);
  window.clearTimeout(prefetchTimer);
  const current = single.value;
  if (current.kind !== "frame") {
    readToken++;
    picture.value = null;
    failure.value = null;
    loading.value = false;
    closeLoupe();
    return;
  }
  readTimer = window.setTimeout(() => void read(current.url), READ_DELAY);
  // After a rest, the frames the next arrow keys reach are read ahead: two below, one above.
  prefetchTimer = window.setTimeout(() => {
    const at = frames.urls.indexOf(current.url);
    const ahead = [at + 1, at + 2, at - 1].map((index) => frames.urls[index]).filter((url): url is string => url !== undefined);
    if (ahead.length > 0) void api.prefetch(ahead).catch(() => undefined);
  }, PREFETCH_DELAY);
}

watch(() => frames.autoStretch, () => { if (single.value.kind === "frame") void read(single.value.url); });

onMounted(() => {
  if (area.value) {
    const measure = (): void => {
      if (area.value) areaSize.value = { width: area.value.clientWidth, height: area.value.clientHeight };
    };
    measure();
    observer = new ResizeObserver(measure);
    observer.observe(area.value);
  }
});
onBeforeUnmount(() => {
  observer?.disconnect();
  window.clearTimeout(readTimer);
  window.clearTimeout(prefetchTimer);
  void api.closeLoupe().catch(() => undefined);
});

// MARK: Loupe

const loupe = ref<{ x: number; y: number } | null>(null);
const loupeZoom = ref(DEFAULT_ZOOM);
const loupeMode = ref<"stars" | "preview">("stars");
const loupePicture = ref<LoupePicture | null>(null);
const stale = ref(false);
const corner = ref<Corner>("bottomRight");
let loupeToken = 0;
let loupeBusy = false;
let loupeAgain = false;

const side = computed(() => panelSide(areaSize.value.width, areaSize.value.height));
const marker = computed<Box | null>(() => {
  const pic = loupePicture.value;
  if (!pic || !loupe.value) return null;
  return markerBox(pic.region, pic.frameWidth, pic.frameHeight, shown.value);
});
watch([marker, side], () => {
  if (marker.value && side.value) corner.value = chooseCorner(corner.value, areaSize.value.width, areaSize.value.height, side.value, HEADER, marker.value);
});
const panel = computed(() => (side.value ? panelBox(corner.value, areaSize.value.width, areaSize.value.height, side.value, HEADER) : null));

/** One request at a time, the newest position wins; the old crop stays, dimmed, until the new one is there. */
async function askLoupe(): Promise<void> {
  const current = single.value;
  if (current.kind !== "frame" || !loupe.value || !side.value) return;
  if (loupeBusy) {
    loupeAgain = true;
    return;
  }
  loupeBusy = true;
  stale.value = true;
  const token = ++loupeToken;
  try {
    const answer = await api.loupe({ url: current.url, x: loupe.value.x, y: loupe.value.y, zoom: loupeZoom.value, panel: side.value, mode: loupeMode.value, autoStretch: frames.autoStretch });
    if (token === loupeToken && loupe.value) {
      loupePicture.value = answer;
      stale.value = false;
      await nextTick();
      draw(loupeCanvas.value, answer);
    }
  } catch (error) {
    failure.value = errorText(error);
  } finally {
    loupeBusy = false;
    if (loupeAgain) {
      loupeAgain = false;
      void askLoupe();
    }
  }
}

function place(event: PointerEvent): void {
  const box = area.value?.getBoundingClientRect();
  if (!box) return;
  const at = positionAt(event.clientX - box.left, event.clientY - box.top, shown.value);
  if (!at) return;
  loupe.value = at;
  void askLoupe();
}
function onDown(event: PointerEvent): void {
  if (single.value.kind !== "frame" || !picture.value) return;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  place(event);
}
function onMove(event: PointerEvent): void {
  if ((event.currentTarget as HTMLElement).hasPointerCapture(event.pointerId)) place(event);
}
function closeLoupe(): void {
  loupe.value = null;
  loupePicture.value = null;
  loupeToken++;
  void api.closeLoupe().catch(() => undefined);
}
function onKey(event: KeyboardEvent): void {
  if (!loupe.value) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    closeLoupe();
    return;
  }
  const arrows: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  const step = arrows[event.key];
  const pic = loupePicture.value;
  if (!step || !pic) return;
  // One step is a quarter of the region the loupe shows, at least two pixels.
  event.preventDefault();
  event.stopPropagation();
  const pixels = (extent: number): number => Math.max(2, extent / 4);
  loupe.value = {
    x: Math.min(1, Math.max(0, loupe.value.x + (step[0] * pixels(pic.region.width)) / pic.frameWidth)),
    y: Math.min(1, Math.max(0, loupe.value.y + (step[1] * pixels(pic.region.height)) / pic.frameHeight)),
  };
  void askLoupe();
}
watch([loupeZoom, loupeMode], () => void askLoupe());
// Declared after the loupe state: the first run closes a loupe that is not there yet.
watch(() => (single.value.kind === "frame" ? single.value.url : single.value.kind), schedule, { immediate: true });

const note = computed(() => {
  const current = single.value;
  if (current.kind === "none") return t(READS.none);
  if (current.kind === "many") return t(READS.many);
  if (current.kind === "missing") return t(READS.missing);
  return failure.value;
});
const title = computed(() => (single.value.kind === "frame" || single.value.kind === "missing" ? single.value.name : t("Preview")));
const PLACEMENT_HELP: Record<Placement, () => string> = {
  left: () => t("Show the preview left of the table"),
  right: () => t("Show the preview right of the table"),
  top: () => t("Show the preview above the table"),
  bottom: () => t("Show the preview below the table"),
};
</script>

<template>
  <section class="preview" :aria-label="t('Preview')">
    <header class="bar">
      <span class="title" :title="title">{{ title }}</span>
      <label class="switch" :title="t('Shows the frame with an automatic stretch; off shows the linear data.')">
        <input v-model="frames.autoStretch" type="checkbox" role="switch" />
        <span>{{ t("Auto-Stretch") }}</span>
      </label>
      <span class="placements" role="group" :aria-label="t('Preview')">
        <button
          v-for="placement in PLACEMENTS"
          :key="placement"
          type="button"
          class="place"
          :class="{ on: frames.previewPlacement === placement }"
          :aria-pressed="frames.previewPlacement === placement"
          :aria-label="PLACEMENT_HELP[placement]()"
          :title="PLACEMENT_HELP[placement]()"
          @click="setPlacement(placement)"
        >
          <Icon :name="`preview-${placement}`" />
        </button>
      </span>
    </header>

    <div
      ref="area"
      class="area"
      :tabindex="picture ? 0 : -1"
      :aria-label="loupe ? t('Loupe') : picture ? t('Click or drag on the image to magnify a spot.') : undefined"
      @pointerdown="onDown"
      @pointermove="onMove"
      @keydown="onKey"
    >
      <canvas v-show="picture" ref="canvas" class="picture" :style="{ left: shown.x + 'px', top: shown.y + 'px', width: shown.width + 'px', height: shown.height + 'px' }"></canvas>
      <div v-if="marker" class="marker" :style="{ left: marker.x + 'px', top: marker.y + 'px', width: marker.width + 'px', height: marker.height + 'px' }"></div>
      <p v-if="note" class="note" :class="{ error: single.kind === 'frame' }" role="status">{{ note }}</p>
      <p v-else-if="loading && !picture" class="note" role="status">…</p>

      <div v-if="loupe && panel && loupePicture" class="panel" role="group" :aria-label="t('Loupe')" :style="{ left: panel.x + 'px', top: panel.y + 'px', width: panel.width + 'px' }" @pointerdown.stop>
        <header class="phead">
          <select v-model="loupeMode" :aria-label="t('Loupe View')" :title="t('Stars: hot pixels corrected, brightness only, stretched to show the stars. Preview: color, like the preview.')">
            <option value="stars">{{ t("Stars") }}</option>
            <option value="preview">{{ t("Preview") }}</option>
          </select>
          <select v-model.number="loupeZoom" :aria-label="t('Zoom')">
            <option v-for="zoom in ZOOMS" :key="zoom" :value="zoom">{{ zoom }}×</option>
          </select>
          <button type="button" class="fr-btn-ghost close" :aria-label="t('Close Loupe')" :title="t('Close Loupe')" @click="closeLoupe()"><Icon name="x" size="10px" /></button>
        </header>
        <canvas ref="loupeCanvas" class="crop" :class="{ stale }" :style="{ width: panel.width + 'px', height: panel.width + 'px' }"></canvas>
      </div>
    </div>
  </section>
</template>

<style scoped>
.preview {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  height: 100%;
  background: var(--panel);
}
.bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: var(--s-12);
  height: var(--h-row);
  padding: 0 var(--s-12);
  border-bottom: var(--hairline) solid var(--line);
}
.title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-s);
  color: var(--muted);
}
.switch {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  font-size: var(--fs-s);
}
.placements {
  display: flex;
  gap: var(--s-2);
}
.place {
  width: 26px;
  height: 22px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--r);
  background: transparent;
  color: var(--icon);
  padding: 0;
}
.place:hover {
  background: var(--raised-h);
}
.place.on {
  background: var(--accent-soft);
  color: var(--accent-ink);
}
.area {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
  background: var(--canvas);
  color: var(--on-canvas);
  cursor: crosshair;
  touch-action: none;
}
.picture {
  position: absolute;
  image-rendering: auto;
}
.marker {
  position: absolute;
  border: 1px solid var(--accent);
  box-shadow: 0 0 0 var(--hairline) var(--scrim);
  pointer-events: none;
}
.note {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0;
  padding: var(--s-16);
  text-align: center;
  color: var(--on-canvas-muted);
  pointer-events: none;
}
.note.error {
  color: var(--danger);
}
.panel {
  position: absolute;
  background: var(--canvas-chrome);
  border: var(--hairline) solid var(--canvas-line);
  border-radius: var(--r);
  overflow: hidden;
  cursor: default;
}
.phead {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  height: 26px;
  padding: 0 var(--s-4);
}
.phead select {
  height: 20px;
  font-size: var(--fs-xs);
}
.close {
  margin-left: auto;
  padding: 0 var(--s-4);
  height: 20px;
  color: var(--on-canvas-muted);
}
.crop {
  display: block;
  image-rendering: pixelated;
  background: var(--present-bg);
}
.crop.stale {
  opacity: 0.5;
}
</style>
