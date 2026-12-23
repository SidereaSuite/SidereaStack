<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { language, t } from "../i18n";
import type { HistogramMarker } from "../logic/parameters";
import { numberOf } from "../logic/parameters";
import {
  autozero, clipLevels, handles as markerHandles, hasChannelSets, markerLevels, movingMarker, selecting, STRETCH_CHANNELS, synced, visibleParameters,
  type ChannelExtremes, type StretchChannel,
} from "../logic/stretchControls";
import {
  clippedSummary, initialViewport, isInitialViewport, MAX_X_ZOOM, rangeOf, zoomRatio, zoomX, type ClippingCount, type StretchViewport,
} from "../logic/stretchPlot";
import { saveSetting } from "../projectState";
import { selectedModule, setValue, setValues, state } from "../state";
import { stretchClipping, stretchCurve, stretchExtremes, stretchHistogram } from "../stretch";
import NumberControl from "./NumberControl.vue";
import StretchAxis from "./StretchAxis.vue";
import StretchPlot from "./StretchPlot.vue";
import StretchTriangles from "./StretchTriangles.vue";

// The Stretch panel (SIDEREA-272; Swift: `StretchWindow`): the output and input histograms, the open module's transfer curve over the input
// one, the triangles that move its markers, zoom, the channel choice, Autozero and the clipping counts. It only reads and writes the values
// of the open module: the module, its parameters and the channel come from `state`, and it knows no module ids: markers, channels and
// conditions are read from the parameter descriptors (`logic/stretchControls.ts`), the curve comes from the module's transfer curve in Rust.
const module = computed(() => selectedModule());
const descriptors = computed(() => module.value?.parameters ?? []);

/** Minimum and maximum of every channel of the open image: there are as many entries as the image has channels. */
const extremes = ref<ChannelExtremes[]>([]);
const channelCount = computed(() => extremes.value.length);
const isColor = computed(() => channelCount.value === 3);
/** The channel whose parameter set is shown; null is RGB/K, the linked set. */
const channel = ref<StretchChannel | null>(null);
const channelIndex = computed(() => (channel.value === null ? null : STRETCH_CHANNELS.indexOf(channel.value)));
const shownChannels = computed(() => (channelIndex.value !== null ? [channelIndex.value] : Array.from({ length: Math.max(channelCount.value, 1) }, (_, index) => index)));
const TINTS = ["var(--ch-r)", "var(--ch-g)", "var(--ch-b)"];
const tints = computed(() => (isColor.value ? shownChannels.value.map((index) => TINTS[index] ?? "var(--accent)") : ["var(--accent)"]));
const isLog = computed(() => state.settings.histogramLogScale);

const inputViewport = ref<StretchViewport>(initialViewport());
const outputViewport = ref<StretchViewport>(initialViewport());
const inputRange = computed(() => rangeOf(inputViewport.value));
const outputRange = computed(() => rangeOf(outputViewport.value));

const COLUMNS = 300;
const CURVE_POINTS = 160;

/** Runs `load` at most once per frame: the wheel and a slider send many events, and only the newest picture matters. */
function perFrame(load: () => Promise<void>): () => void {
  let queued = false;
  return () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      void load();
    });
  };
}

// ---- measurements of the open image ------------------------------------------------------------------------------------

let measureToken = 0;
async function measure(): Promise<void> {
  const token = ++measureToken;
  try {
    const measured = await stretchExtremes();
    if (token === measureToken) extremes.value = measured ?? [];
  } catch {
    if (token === measureToken) extremes.value = [];
  }
}
// The histogram of the state is read again whenever the image of the active window changes: that is the moment to measure again.
watch(() => [state.activeId, state.histogram], () => void measure(), { immediate: true });

// The channel follows the values: nothing but RGB/K unless they ask for separate channels of a colour image (a Reset, a Channels choice).
watch(
  [() => state.values, channelCount],
  () => {
    const next = synced(descriptors.value, state.values, channel.value, channelCount.value);
    channel.value = next.channel;
    if (next.values !== state.values) setValues(next.values);
  },
  { immediate: true },
);

// ---- the plots ---------------------------------------------------------------------------------------------------------

const inputColumns = ref<number[][] | null>(null);
const outputColumns = ref<number[][] | null>(null);
const curve = ref<number[] | null>(null);
const clipping = ref<ClippingCount[]>([]);

let inputToken = 0;
const loadInput = perFrame(async () => {
  const token = ++inputToken;
  if (channelCount.value === 0) {
    inputColumns.value = null;
    return;
  }
  const [start, end] = inputRange.value;
  try {
    // Zoomed in, the 1024 bins of the analysis cannot place a shadows point: the fine histogram does.
    const plot = await stretchHistogram({ source: inputViewport.value.xZoom > 1 ? "fine" : "input", columns: COLUMNS, log: isLog.value, start, end, channels: shownChannels.value });
    if (token === inputToken) inputColumns.value = plot?.channels ?? null;
  } catch {
    if (token === inputToken) inputColumns.value = null;
  }
});
watch([inputViewport, shownChannels, isLog, channelCount, () => state.histogram], loadInput, { immediate: true });

let outputToken = 0;
const loadOutput = perFrame(async () => {
  const token = ++outputToken;
  if (channelCount.value === 0) {
    outputColumns.value = null;
    return;
  }
  const [start, end] = outputRange.value;
  try {
    const plot = await stretchHistogram({ source: "output", columns: COLUMNS, log: isLog.value, start, end, channels: shownChannels.value });
    if (token === outputToken) outputColumns.value = plot?.channels ?? null;
  } catch {
    if (token === outputToken) outputColumns.value = null;
  }
});
watch([outputViewport, shownChannels, isLog, channelCount, () => state.session?.preview.revision, () => state.session?.preview.hasPicture], loadOutput, { immediate: true });

let curveToken = 0;
const loadCurve = perFrame(async () => {
  const token = ++curveToken;
  const open = module.value;
  if (!open || channelCount.value === 0) {
    curve.value = null;
    return;
  }
  const [start, end] = inputRange.value;
  try {
    const samples = await stretchCurve(open.id, state.values, channelIndex.value ?? 0, CURVE_POINTS, start, end);
    if (token === curveToken) curve.value = samples;
  } catch {
    if (token === curveToken) curve.value = null;
  }
});
watch([() => state.values, inputViewport, channelIndex, channelCount, () => module.value?.id], loadCurve, { immediate: true });

// How many values the levels clip: counted again a moment after the levels stopped moving, for the newest levels only.
const levels = computed(() => clipLevels(descriptors.value, state.values, channelCount.value));
let clipTimer: number | undefined;
let clipToken = 0;
watch(
  [levels, () => state.histogram],
  () => {
    window.clearTimeout(clipTimer);
    clipTimer = window.setTimeout(async () => {
      const token = ++clipToken;
      if (channelCount.value === 0) {
        clipping.value = [];
        return;
      }
      try {
        const counts = await stretchClipping(levels.value);
        if (token === clipToken) clipping.value = counts;
      } catch {
        if (token === clipToken) clipping.value = [];
      }
    }, 60);
  },
  { immediate: true },
);
onBeforeUnmount(() => window.clearTimeout(clipTimer));

// The live preview runs while the panel is open, so the output histogram has a picture to count (Swift: it starts with the module).
onMounted(() => {
  if (!state.session?.preview.hasPicture) setValues({ ...state.values });
});

// ---- the controls ------------------------------------------------------------------------------------------------------

const shownHandles = computed(() => markerHandles(descriptors.value, state.values, channel.value));
const shownMarkers = computed(() => markerLevels(descriptors.value, state.values, channel.value));
const parameters = computed(() => visibleParameters(descriptors.value, state.values, channel.value).filter((descriptor) => descriptor.kind.type === "number"));
const showsChannelChoice = computed(() => isColor.value && hasChannelSets(descriptors.value));

const channelName = (name: StretchChannel): string => (name === "red" ? t("Red") : name === "green" ? t("Green") : t("Blue"));

/** "Channels: Separate": the module's channel choice and the option it has now. */
const modeText = computed(() => {
  if (!showsChannelChoice.value) return null;
  const descriptor = descriptors.value.find((candidate) => candidate.id === "channels");
  const value = state.values.channels;
  if (descriptor?.kind.type !== "choice" || value === undefined || !("choice" in value)) return null;
  const option = descriptor.kind.options.find((candidate) => candidate.id === value.choice);
  return option ? t("Channels: %@", option.label) : null;
});

function choose(next: StretchChannel | null): void {
  const chosen = selecting(descriptors.value, next, state.values, channel.value, channelCount.value);
  channel.value = chosen.channel;
  setValues(chosen.values);
}

function moveMarker(marker: HistogramMarker, level: number): void {
  const next = movingMarker(descriptors.value, marker, level, state.values, channel.value);
  if (next !== state.values) setValues(next);
}

function zeroMarker(marker: HistogramMarker): void {
  setValues(autozero(descriptors.value, marker, extremes.value, state.values, channel.value, channelCount.value));
}

const usesClipReadout = (marker: HistogramMarker | undefined): marker is "shadows" | "highlights" => marker === "shadows" || marker === "highlights";

/** "Clipped 1,234 · 0.05 %". On RGB/K of a colour image the three channels count together (the percent is of one channel, so up to 300 %). */
function clippedText(marker: "shadows" | "highlights"): string | null {
  const summary = clippedSummary(clipping.value, marker, channelIndex.value);
  if (!summary) return null;
  const count = new Intl.NumberFormat(language.value).format(summary.clipped);
  const percent = new Intl.NumberFormat(language.value, { style: "percent", minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(summary.fraction);
  return summary.combined ? t("Clipped (R+G+B) %@ · %@", count, percent) : t("Clipped %@ · %@", count, percent);
}

const zoomedAtAll = computed(() => !isInitialViewport(inputViewport.value) || !isInitialViewport(outputViewport.value));
const zoomText = computed(() => `x ${zoomRatio(inputViewport.value.xZoom)}  y ${zoomRatio(inputViewport.value.yZoom)}`);
const resetZoom = (): void => {
  inputViewport.value = initialViewport();
  outputViewport.value = initialViewport();
};

const hasImage = computed(() => state.activeId !== null && channelCount.value > 0);
const inputEmpty = computed(() => (!hasImage.value ? t("No image") : inputColumns.value ? null : t("Loading histogram…")));
const outputEmpty = computed(() => (!hasImage.value ? t("No image") : outputColumns.value ? null : t("Loading histogram…")));

/** "logarithmic, shadows at 0.0200, …": what the plot says to a screen reader. */
const spokenInput = computed(() => {
  const parts = [isLog.value ? t("logarithmic") : t("linear")];
  for (const marker of shownMarkers.value) {
    const level = marker.level.toFixed(4);
    parts.push(marker.marker === "shadows" ? t("shadows at %@", level) : marker.marker === "midtones" ? t("midtones at %@", level) : t("highlights at %@", level));
  }
  return parts.join(", ");
});
const spokenOutput = computed(() => (isLog.value ? t("logarithmic") : t("linear")));
</script>

<template>
  <div class="stretch">
    <div class="controls">
      <div v-if="showsChannelChoice" class="seg" role="group" :aria-label="t('Channel')">
        <button :class="{ on: channel === null }" :aria-pressed="channel === null" :aria-label="t('All channels')" @click="choose(null)">RGB/K</button>
        <button v-for="name in STRETCH_CHANNELS" :key="name" :class="{ on: channel === name }" :aria-pressed="channel === name" :aria-label="channelName(name)" @click="choose(name)">
          {{ name.charAt(0).toUpperCase() }}
        </button>
      </div>
      <span v-if="modeText" class="mode">{{ modeText }}</span>
    </div>

    <StretchPlot
      v-model:viewport="outputViewport"
      :columns="outputColumns"
      :tints="tints"
      :empty-text="outputEmpty"
      :label="t('Output histogram')"
      :spoken="spokenOutput"
      :is-log="isLog"
    />
    <StretchAxis v-if="outputViewport.xZoom > 1" :range="outputRange" />

    <StretchPlot
      v-model:viewport="inputViewport"
      :columns="inputColumns"
      :tints="tints"
      :markers="shownMarkers"
      :curve="curve"
      :empty-text="inputEmpty"
      :label="t('Input histogram')"
      :spoken="spokenInput"
      scale-switch
      :is-log="isLog"
      @toggle-scale="saveSetting({ histogramLogScale: !isLog })"
    />
    <StretchTriangles :handles="shownHandles" :range="inputRange" :channel-name="channel ? channelName(channel) : null" @move="moveMarker" />
    <StretchAxis :range="inputRange" />

    <div class="zoom">
      <button class="btn small" :disabled="inputViewport.xZoom <= 1" :title="t('Zoom Out')" :aria-label="t('Zoom Out')" @click="inputViewport = zoomX(inputViewport, 0.5, 0.5)">−</button>
      <span class="mono" :title="t('Scroll to zoom in x around the pointer, hold ⌥ to zoom in y, scroll sideways to move.')" :aria-label="t('Zoom')">{{ zoomText }}</span>
      <button class="btn small" :disabled="inputViewport.xZoom >= MAX_X_ZOOM" :title="t('Zoom In')" :aria-label="t('Zoom In')" @click="inputViewport = zoomX(inputViewport, 2, 0.5)">+</button>
      <button class="btn small" :disabled="!zoomedAtAll" :title="t('Reset Zoom')" :aria-label="t('Reset Zoom')" @click="resetZoom()">1:1</button>
    </div>

    <div v-for="descriptor in parameters" :key="descriptor.id" class="param">
      <NumberControl
        v-if="descriptor.kind.type === 'number'"
        :label="descriptor.label"
        :model-value="numberOf(state.values, descriptor)"
        :min="descriptor.kind.min"
        :max="descriptor.kind.max"
        :scale="descriptor.kind.scale"
        @update:model-value="setValue(descriptor.id, { number: $event })"
      />
      <div v-if="usesClipReadout(descriptor.histogramMarker)" class="clipping">
        <button class="btn small" :disabled="extremes.length === 0" :title="t('Set the point as tight as possible without clipping a value.')" @click="zeroMarker(descriptor.histogramMarker)">
          {{ t("Autozero") }}
        </button>
        <span class="mono clipped">{{ clippedText(descriptor.histogramMarker) }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.stretch {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
.controls {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  min-height: var(--h-btn);
}
.mode {
  color: var(--muted);
}
.zoom {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--s-6);
}
.zoom .mono {
  color: var(--text);
}
.btn.small {
  height: var(--h-field);
  padding: 0 var(--s-8);
}
.param {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.clipping {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-8);
}
.clipped {
  color: var(--text);
}
</style>
