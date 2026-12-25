<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, toRef, watch } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { errorText } from "../../api";
import * as api from "../api";
import { DEFAULT_ZOOM, ZOOMS, chooseCorner, fit, markerBox, panelBox, panelSide, positionAt, type Box, type Corner } from "../../frames/logic/loupe";
import { preloadWindow, transportAction } from "../logic/transport";
import { analyze, loadStars, rowOf, runTransport } from "../state";
import type { LoupePicture, Picture, Placed } from "../types";

// The preview of the selected light with its loupe, the circles of the measured stars and, once the reference frame is solved, the nebulae,
// galaxies, named stars and constellations in it (Swift `AnalyzePreview`). Lights of one kind share a stretch, so a cloud shows as the
// darkening it is. Rust makes the pictures; this asks after a short rest so that moving through the table does not read a frame per row.
const READ_DELAY = 120;
const PREFETCH_DELAY = 500;
/** The pictures kept ready around the shown frame (Swift: `keptBehind` 2 and `keptAhead` 8): a few while stepping, more while playing, which only goes forward. */
const READY = { idle: { ahead: 2, behind: 1 }, playing: { ahead: 6, behind: 2 } } as const;
/** Frames read at the same time (the readers of Rust, `READERS`). */
const LANES = 3;
const MAX_HELD = 14;
const HEADER = 26;

const single = computed(() => {
  if (analyze.selection.urls.size > 1) return { kind: "many" as const };
  const url = [...analyze.selection.urls][0];
  if (!url) return { kind: "none" as const };
  const row = rowOf(url);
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
/** Points of the view per pixel of the frame. */
const scale = computed(() => (picture.value && picture.value.frameWidth > 0 ? shown.value.width / picture.value.frameWidth : 0));

function draw(target: HTMLCanvasElement | null, data: { width: number; height: number; rgba: Uint8ClampedArray }): void {
  if (!target) return;
  target.width = data.width;
  target.height = data.height;
  target.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(data.rgba), data.width, data.height), 0, 0);
}

// The pictures of the frames around the shown one, already read, so stepping and playback show a frame at once. A key says how the picture was
// stretched; a read that is under way is shared by whoever asks for the frame.
const held = new Map<string, Picture>();
const reading = new Map<string, Promise<Picture>>();
let preloadToken = 0;
const heldKey = (url: string): string => `${analyze.sharedStretch ? "shared" : "own"}|${url}`;

function fetchPicture(url: string): Promise<Picture> {
  const key = heldKey(url);
  const ready = held.get(key);
  if (ready) return Promise.resolve(ready);
  const running = reading.get(key);
  if (running) return running;
  const started = api.preview(url, analyze.sharedStretch).then((answer) => {
    held.set(key, answer);
    while (held.size > MAX_HELD) held.delete(held.keys().next().value as string);
    return answer;
  }).finally(() => reading.delete(key));
  reading.set(key, started);
  return started;
}

/** Reads the frames around `url` that are not held yet, nearest first, a few at a time; the pictures that fell out of the window go. */
async function preload(url: string): Promise<void> {
  const token = ++preloadToken;
  const { ahead, behind } = analyze.playing ? READY.playing : READY.idle;
  const wanted = preloadWindow(url, analyze.rows, analyze.skipExcluded, ahead, behind);
  const keep = new Set([url, ...wanted].map(heldKey));
  for (const key of [...held.keys()]) if (!keep.has(key)) held.delete(key);
  const queue = wanted.filter((frame) => !held.has(heldKey(frame)));
  const lane = async (): Promise<void> => {
    for (let frame = queue.shift(); frame !== undefined && token === preloadToken; frame = queue.shift()) {
      // A frame that cannot be read is reported when it is shown.
      await fetchPicture(frame).catch(() => undefined);
    }
  };
  await Promise.all(Array.from({ length: LANES }, lane));
}

async function read(url: string): Promise<void> {
  const token = ++readToken;
  loading.value = !held.has(heldKey(url));
  failure.value = null;
  try {
    const answer = await fetchPicture(url);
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
    void loadStars(null);
    closeLoupe();
    return;
  }
  // A frame that is ready, or any frame while playing, shows without the rest that keeps a fast pass over the table from reading each row.
  const at = analyze.playing || held.has(heldKey(current.url)) ? 0 : READ_DELAY;
  readTimer = window.setTimeout(() => {
    void read(current.url);
    void loadStars(current.url);
  }, at);
  prefetchTimer = window.setTimeout(() => void preload(current.url), analyze.playing ? 0 : PREFETCH_DELAY);
}
// Another stretch (the choice, or the first light of a kind that changed) is another picture of every frame.
// The map comes in any order, so it is sorted before it is compared.
const stretchSignature = (): string =>
  `${analyze.sharedStretch}|${Object.entries(analyze.status.stretchReferences).sort(([a], [b]) => (a < b ? -1 : 1)).map((entry) => entry.join(">")).join("|")}`;
watch(stretchSignature, () => {
  held.clear();
  const current = single.value;
  if (current.kind === "frame") {
    void read(current.url);
    void preload(current.url);
  }
});
// Playing reads further ahead, and Skip excluded changes which frames come next.
watch(() => [analyze.playing, analyze.skipExcluded], () => {
  window.clearTimeout(prefetchTimer);
  if (single.value.kind === "frame") void preload(single.value.url);
});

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
  preloadToken++;
  held.clear();
  void api.closeLoupe().catch(() => undefined);
});

// MARK: Stars and objects

/** The circles of the measured stars: radius 1.5 FWHM, at least 3 points, the centre of the pixel. */
const starCircles = computed(() => {
  if (!analyze.showStars || !analyze.stars || !picture.value || scale.value <= 0) return [];
  return analyze.stars.stars.map(([x, y, fwhm]) => ({
    cx: shown.value.x + (x + 0.5) * scale.value,
    cy: shown.value.y + (y + 0.5) * scale.value,
    r: Math.max(3, 1.5 * fwhm * scale.value),
  }));
});

/** The reference frame's solve only places objects on the frame it was made for. */
const field = computed(() => analyze.field);
const objectsHere = computed(() => analyze.showObjects && field.value?.state === "solved" && field.value.reference === (single.value.kind === "frame" ? single.value.url : null) && scale.value > 0);
const highlighted = computed(() => analyze.highlighted);
const placed = ref<Placed[]>([]);
let labelToken = 0;
async function placeLabels(): Promise<void> {
  const token = ++labelToken;
  if (!objectsHere.value) {
    placed.value = [];
    return;
  }
  try {
    const labels = await api.labels(scale.value, shown.value.width, shown.value.height, highlighted.value);
    if (token === labelToken) placed.value = labels;
  } catch {
    if (token === labelToken) placed.value = [];
  }
}
watch([objectsHere, scale, highlighted, () => field.value?.solved], () => void placeLabels(), { immediate: true });

const markers = computed(() => {
  const solved = objectsHere.value ? field.value?.solved : null;
  if (!solved) return [];
  return solved.objects.map((object) => {
    const cx = shown.value.x + object.x * scale.value;
    const cy = shown.value.y + object.y * scale.value;
    return { id: object.id, shape: object.shape, cx, cy, rx: Math.max(3, object.semiMajor * scale.value), ry: Math.max(3, object.semiMinor * scale.value), angle: object.angle, on: object.id === highlighted.value };
  });
});
const skyStars = computed(() => {
  const solved = objectsHere.value ? field.value?.solved : null;
  return (solved?.stars ?? []).map((star) => ({ id: star.id, cx: shown.value.x + star.x * scale.value, cy: shown.value.y + star.y * scale.value, on: star.id === highlighted.value }));
});

// MARK: Loupe

// The spot is in the state of the step, so the View menu can open the loupe in the middle and move it (`centerLoupe`, `moveLoupe`).
const loupe = toRef(analyze, "loupe");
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
    const answer = await api.loupe({ url: current.url, x: loupe.value.x, y: loupe.value.y, zoom: loupeZoom.value, panel: side.value, mode: loupeMode.value, autoStretch: true }, analyze.sharedStretch);
    if (token === loupeToken && loupe.value) {
      loupePicture.value = answer;
      analyze.loupeRegion = { region: answer.region, frameWidth: answer.frameWidth, frameHeight: answer.frameHeight };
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
  analyze.loupeRegion = null;
  loupeToken++;
  void api.closeLoupe().catch(() => undefined);
}
function onKey(event: KeyboardEvent): void {
  // The image takes the keys of the transport (← → Space X); the loupe moves with Option and the arrow keys, which are the commands View → Move Loupe.
  const action = transportAction(event);
  if (action) {
    event.preventDefault();
    runTransport(action);
    return;
  }
  if (!loupe.value) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    closeLoupe();
    return;
  }
}
// Every new spot asks for its picture, whoever set it: a click, a drag or the View menu.
watch([loupe, loupeZoom, loupeMode], () => void askLoupe());
// A loupe can open while a frame is shown; leaving the step takes the spot with it.
watch(picture, (shownNow) => (analyze.loupeAvailable = shownNow !== null), { immediate: true });
onBeforeUnmount(() => {
  analyze.loupeAvailable = false;
  analyze.loupe = null;
  analyze.loupeRegion = null;
});
watch(() => (single.value.kind === "frame" ? single.value.url : single.value.kind), schedule, { immediate: true });

const READS = { none: "Select a frame to preview it.", many: "Select a single frame to preview it.", missing: "The file of this frame was not found." } as const;
const note = computed(() => {
  const current = single.value;
  if (current.kind === "none") return t(READS.none);
  if (current.kind === "many") return t(READS.many);
  if (current.kind === "missing") return t(READS.missing);
  return failure.value;
});
const title = computed(() => (single.value.kind === "frame" || single.value.kind === "missing" ? single.value.name : t("Preview")));
const canShowObjects = computed(() => field.value?.state === "solved");
</script>

<template>
  <section class="preview" :aria-label="t('Preview')">
    <header class="bar">
      <span class="title" :title="title">{{ title }}</span>
      <label class="switch" :title="t('Stars the analysis found, circled in the preview.')">
        <input v-model="analyze.showStars" type="checkbox" role="switch" />
        <span>{{ t("Show Stars") }}</span>
      </label>
      <label class="switch" :title="canShowObjects ? t('Nebulae, galaxies, named stars and constellations in the reference frame.') : t('Available once the reference frame is solved.')">
        <input :checked="analyze.showObjects" :disabled="!canShowObjects" type="checkbox" role="switch" @change="($event.target as HTMLInputElement).checked ? (analyze.touchedObjects = true, analyze.showObjects = true) : (analyze.touchedObjects = true, analyze.showObjects = false)" />
        <span>{{ t("Show Objects") }}</span>
      </label>
      <label class="switch" :title="t('Lights of the same kind share one stretch, so a cloud shows as the darkening it is.')">
        <input v-model="analyze.sharedStretch" type="checkbox" role="switch" />
        <span>{{ t("Shared Stretch") }}</span>
      </label>
    </header>

    <div ref="area" class="area" :tabindex="picture ? 0 : -1" :aria-label="loupe ? t('Loupe') : picture ? t('Click or drag on the image to magnify a spot.') : undefined" @pointerdown="onDown" @pointermove="onMove" @keydown="onKey">
      <canvas v-show="picture" ref="canvas" class="picture" :style="{ left: shown.x + 'px', top: shown.y + 'px', width: shown.width + 'px', height: shown.height + 'px' }"></canvas>
      <svg v-if="picture" class="overlay" :width="areaSize.width" :height="areaSize.height" aria-hidden="true">
        <circle v-for="(star, index) in starCircles" :key="`s${index}`" :cx="star.cx" :cy="star.cy" :r="star.r" class="star" />
        <g v-for="object in markers" :key="object.id" :class="{ on: object.on }">
          <ellipse v-if="object.shape === 'ellipse'" :cx="object.cx" :cy="object.cy" :rx="object.rx + (object.on ? 2 : 0)" :ry="object.ry + (object.on ? 2 : 0)" :transform="`rotate(${object.angle} ${object.cx} ${object.cy})`" class="object" />
          <path v-else :d="`M ${object.cx - 4} ${object.cy} h 8 M ${object.cx} ${object.cy - 4} v 8`" class="object" />
        </g>
        <circle v-for="star in skyStars" :key="star.id" :cx="star.cx" :cy="star.cy" :r="star.on ? 7 : 5" class="object ring" :class="{ on: star.on }" />
        <g v-for="label in placed" :key="label.id">
          <rect :x="shown.x + label.x" :y="shown.y + label.y" :width="label.width" :height="label.height" rx="3" class="label-box" />
          <text :x="shown.x + label.x + 4" :y="shown.y + label.y + label.height / 2" dominant-baseline="middle" class="label-text">{{ label.text }}</text>
        </g>
      </svg>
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
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s-4) var(--s-12);
  /* The three switches break into a second row in a narrow column instead of leaving it. */
  min-height: var(--h-row);
  padding: var(--s-4) var(--s-12);
  border-bottom: var(--hairline) solid var(--line);
}
.title {
  flex: 1 1 6em;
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
  white-space: nowrap;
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
}
.overlay {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.star {
  fill: none;
  stroke: var(--accent);
  stroke-width: 1;
  opacity: 0.85;
}
.object {
  fill: none;
  stroke: var(--on-canvas);
  stroke-width: 1.2;
}
.on .object,
.object.on {
  stroke: var(--accent);
  stroke-width: 2.4;
}
.ring {
  stroke-dasharray: 2 2;
}
.label-box {
  fill: var(--canvas-chrome);
}
.label-text {
  fill: var(--on-canvas);
  font-size: var(--fs-xs);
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
