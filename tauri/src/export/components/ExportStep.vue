<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import { platform } from "../../commands";
import HelpButton from "../../components/HelpButton.vue";
import { stepTopic } from "../../logic/help";
import { stepTitle } from "../../logic/workflow";
import { state as app } from "../../state";
import { reveal } from "../../frames/api";
import { revealKey } from "../../frames/logic/reveal";
import * as api from "../api";
import { FORMATS, type Format, type PresetName } from "../types";
import { LONG_EDGES, parseEdge, sizeChoice, sizeText } from "../logic/size";
import { answerQuestion, chooseFolder, chooseFormat, choosePreset, chooseReport, destination, exportStep, runExport, setOptions, startExport, writeReport } from "../state";
import OverlayEditor from "./OverlayEditor.vue";
import PreviewOverlay from "./PreviewOverlay.vue";
import "../../frames/frames.css";
import "../export.css";

// The Export step (Swift `ExportPanel`): the format and its options, the name and the destination, the overlay with a preview of what the file
// will look like, and the frame report of a stack as PDF and CSV. A file that is there is never replaced without the question; Return answers
// it with Keep Both.
const FORMAT_NAMES: Record<Format, () => string> = {
  fits32: () => "FITS (32-bit float)",
  xisf32: () => "XISF (32-bit float)",
  tiff32: () => "TIFF (32-bit float)",
  tiff16: () => "TIFF (16-bit)",
  png16: () => "PNG (16-bit)",
  jpeg8: () => "JPEG (8-bit)",
};
const PRESETS: { name: PresetName; label: () => string }[] = [
  { name: "share", label: () => t("Share") },
  { name: "archive", label: () => t("Archive") },
  { name: "print", label: () => t("Print") },
];

onMounted(() => void startExport(app.project?.path ?? null));
watch(() => app.project?.path ?? null, (path) => void startExport(path));

const options = computed(() => exportStep.options);
const overview = computed(() => exportStep.overview);
const choice = computed(() => sizeChoice(options.value?.longEdge ?? null));
const customText = ref("");
const estimate = computed(() => (overview.value ? sizeText(overview.value.bytes, overview.value.isExact, (size) => t("about %@", size)) : ""));
const folder = computed(() => destination());

function chooseSize(event: Event): void {
  const value = (event.target as HTMLSelectElement).value;
  if (!options.value) return;
  if (value === "original") void setOptions({ ...options.value, longEdge: null });
  else if (value === "custom") void setOptions({ ...options.value, longEdge: options.value.longEdge ?? 3000 });
  else void setOptions({ ...options.value, longEdge: Number.parseInt(value, 10) });
}
function setCustom(event: Event): void {
  const edge = parseEdge((event.target as HTMLInputElement).value);
  if (edge !== null && options.value) void setOptions({ ...options.value, longEdge: edge });
}

// MARK: Preview

const canvas = ref<HTMLCanvasElement | null>(null);
const stage = ref<HTMLElement | null>(null);
const box = ref({ width: 0, height: 0 });
const picture = ref({ width: 0, height: 0 });
let observer: ResizeObserver | undefined;
onMounted(() => {
  if (!stage.value) return;
  const measure = (): void => {
    if (stage.value) box.value = { width: stage.value.clientWidth, height: stage.value.clientHeight };
  };
  measure();
  observer = new ResizeObserver(measure);
  observer.observe(stage.value);
});
onBeforeUnmount(() => observer?.disconnect());
// The picture is shown as large as the box allows, so the layer over it and the canvas agree on the scale.
const shown = computed(() => {
  const { width, height } = picture.value;
  if (width === 0 || height === 0) return { width: 0, height: 0 };
  const fit = Math.min(box.value.width / width, box.value.height / height);
  return { width: Math.floor(width * fit), height: Math.floor(height * fit) };
});
const failure = ref<string | null>(null);
let timer: number | undefined;
let token = 0;
async function drawPreview(): Promise<void> {
  const current = ++token;
  if (!options.value || !overview.value?.hasImage) return;
  // The placements the picture is drawn with: what a block has moved since is outlined at once.
  const placements = Object.fromEntries((exportStep.overlay?.overlay.blocks ?? []).map((block) => [block.id, block.placement]));
  try {
    const drawn = await api.preview(options.value);
    const layout = await api.overlayLayout();
    if (current !== token) return;
    failure.value = null;
    exportStep.layout = layout;
    exportStep.previewPlacements = placements;
    picture.value = { width: drawn.width, height: drawn.height };
    await nextTick();
    const target = canvas.value;
    if (!target) return;
    target.width = drawn.width;
    target.height = drawn.height;
    target.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(drawn.rgba), drawn.width, drawn.height), 0, 0);
  } catch (error) {
    if (current === token) failure.value = String(error);
  }
}
// The preview follows every change after a short rest, so dragging a slider does not draw each step.
watch([() => exportStep.options, () => exportStep.overlay, () => exportStep.overview?.hasImage], () => {
  window.clearTimeout(timer);
  timer = window.setTimeout(() => void drawPreview(), 150);
}, { deep: true });

// The question takes the focus on Keep Both, so Return never replaces anything.
const keepBoth = ref<HTMLButtonElement | null>(null);
watch(() => exportStep.question, async (question) => {
  if (!question) return;
  await nextTick();
  keepBoth.value?.focus();
});

const reportFile = computed(() => exportStep.report?.results.find((result) => result.path === exportStep.reportChoice) ?? null);
const reportNeeds = computed(() => (reportFile.value && !reportFile.value.hasReport ? t("This stack was made before frame reports existed, so there is none for it.") : null));
</script>

<template>
  <div class="export-step" :style="{ '--text-scale': app.textSize / 100 }">
    <aside class="export-side" :aria-label="t('Export')">
      <header class="export-head">
        <h2>{{ stepTitle("export") }}</h2>
        <HelpButton :topic="stepTopic('export')" :label="t('Help for the %@ step', stepTitle('export'))" />
      </header>
      <p v-if="exportStep.message" class="export-message" role="alert">{{ exportStep.message }}</p>
      <p v-if="overview && !overview.hasImage" class="export-hint" role="status">{{ t("No image open.") }}</p>

      <fieldset v-if="options" class="export-section">
        <legend>{{ t("Format") }}</legend>
        <div class="seg" role="radiogroup" :aria-label="t('Presets')">
          <button v-for="preset in PRESETS" :key="preset.name" type="button" role="radio" :aria-checked="overview?.preset === preset.name" :class="{ on: overview?.preset === preset.name }" @click="choosePreset(preset.name)">{{ preset.label() }}</button>
          <button type="button" role="radio" :aria-checked="overview?.preset === null" :class="{ on: overview?.preset === null }" disabled>{{ t("Custom") }}</button>
        </div>
        <div class="export-row">
          <label for="export-format">{{ t("Format") }}</label>
          <select id="export-format" :value="options.format" @change="chooseFormat(($event.target as HTMLSelectElement).value as Format)">
            <option v-for="format in FORMATS" :key="format" :value="format">{{ FORMAT_NAMES[format]() }}</option>
          </select>
        </div>
        <div class="export-row">
          <span class="label">{{ t("Stretch") }}</span>
          <div class="seg" role="radiogroup" :aria-label="t('Stretch')" :title="t('As displayed bakes the stretch you see on the canvas into the file. Linear writes the data as it is.')">
            <button type="button" role="radio" :aria-checked="options.asDisplayed" :class="{ on: options.asDisplayed }" @click="setOptions({ ...options, asDisplayed: true })">{{ t("As displayed") }}</button>
            <button type="button" role="radio" :aria-checked="!options.asDisplayed" :class="{ on: !options.asDisplayed }" @click="setOptions({ ...options, asDisplayed: false })">{{ t("Linear") }}</button>
          </div>
        </div>
        <div class="export-row">
          <label for="export-size">{{ t("Size") }}</label>
          <select id="export-size" :value="String(choice)" :disabled="overview?.isMosaic" @change="chooseSize">
            <option value="original">{{ t("Original") }}</option>
            <option v-for="edge in LONG_EDGES" :key="edge" :value="String(edge)">{{ t("Long edge %lld px", edge) }}</option>
            <option value="custom">{{ t("Custom") }}</option>
          </select>
        </div>
        <div v-if="choice === 'custom'" class="export-row">
          <label for="export-edge">{{ t("Long edge") }}</label>
          <input id="export-edge" class="fr-field" inputmode="numeric" :value="customText || options.longEdge" @input="customText = ($event.target as HTMLInputElement).value" @change="setCustom" />
        </div>
        <div v-if="overview?.isLossy" class="export-row">
          <label for="export-quality">{{ t("Quality") }}</label>
          <input id="export-quality" type="range" min="50" max="100" step="1" :value="options.jpegQuality" @change="setOptions({ ...options, jpegQuality: Number(($event.target as HTMLInputElement).value) })" />
          <output>{{ options.jpegQuality }} %</output>
        </div>
        <p v-if="overview?.hasImage" class="export-hint" role="status">{{ overview.outWidth }} × {{ overview.outHeight }} · {{ estimate }}</p>
      </fieldset>

      <fieldset class="export-section">
        <legend>{{ t("Destination") }}</legend>
        <div class="export-row">
          <label for="export-name">{{ t("Name") }}</label>
          <input id="export-name" v-model="exportStep.name" class="fr-field" @input="exportStep.nameTouched = true" @keydown.enter.prevent="runExport()" />
        </div>
        <div class="export-row">
          <span class="label">{{ exportStep.folder ? t("Choose Folder…") : t("Project Folder") }}</span>
          <span class="export-hint" :title="folder ?? undefined">{{ folder ?? t("None") }}</span>
          <button type="button" class="btn" @click="chooseFolder()">{{ t("Choose Folder…") }}</button>
        </div>
        <div class="export-row">
          <button type="button" class="btn primary" :disabled="exportStep.busy || !overview?.hasImage || !exportStep.name.trim()" @click="runExport()">{{ t("Export…") }}</button>
          <button v-if="exportStep.last" type="button" class="btn" @click="reveal([exportStep.last])">{{ t(revealKey(platform)) }}</button>
        </div>
      </fieldset>

      <OverlayEditor />

      <fieldset v-if="exportStep.report" class="export-section">
        <legend>{{ t("Frame Report") }}</legend>
        <p class="export-hint">{{ t("A finished stack is saved with a report on the frames that went into it.") }}</p>
        <div class="export-row">
          <label for="report-result">{{ t("Stack Result") }}</label>
          <select id="report-result" :value="exportStep.reportChoice ?? ''" @change="chooseReport(($event.target as HTMLSelectElement).value || null)">
            <option v-for="result in exportStep.report.results" :key="result.path" :value="result.path">{{ result.hasReport ? result.name : t("%@ (no report)", result.name) }}</option>
          </select>
        </div>
        <div class="export-row">
          <label for="report-level">{{ t("Level") }}</label>
          <select id="report-level" v-model="exportStep.reportLevel" :title="t('The overview is one page: the nights, the totals and the calibration. The detailed report adds every file by night and type. The CSV always lists every file.')">
            <option value="overview">{{ t("Overview") }}</option>
            <option value="detailed">{{ t("Detailed") }}</option>
          </select>
        </div>
        <p v-if="reportNeeds" class="export-hint">{{ reportNeeds }}</p>
        <div class="export-row">
          <button type="button" class="btn" :disabled="exportStep.busy || !reportFile?.hasReport || !folder" @click="writeReport()">{{ t("Export Report") }}</button>
          <button v-if="exportStep.reportWritten" type="button" class="btn" @click="reveal([exportStep.reportWritten.pdf])">{{ t(revealKey(platform)) }}</button>
        </div>
        <p v-if="exportStep.busy" class="export-hint" role="status">{{ t("Writing report…") }}</p>
      </fieldset>
    </aside>

    <section class="export-preview" :aria-label="t('Preview')">
      <div ref="stage" class="stage">
        <div v-show="overview?.hasImage && !failure" class="picture" :style="{ width: shown.width + 'px', height: shown.height + 'px' }">
          <canvas ref="canvas" :style="{ width: shown.width + 'px', height: shown.height + 'px' }" :aria-label="t('Preview')" role="img"></canvas>
          <PreviewOverlay v-if="exportStep.layout && shown.width > 0" :width="shown.width" :height="shown.height" />
        </div>
      </div>
      <p v-if="!overview?.hasImage">{{ t("No image open.") }}</p>
      <p v-else-if="failure" role="alert">{{ failure }}</p>
    </section>

    <div v-if="exportStep.question" class="export-scrim" @keydown.esc="answerQuestion(null)">
      <div class="export-dialog" role="alertdialog" aria-modal="true" :aria-label="t('A file with this name already exists in this folder.')">
        <h2>{{ exportStep.question.fileName }}</h2>
        <p>{{ t("A file with this name already exists in this folder.") }}</p>
        <div class="actions">
          <button type="button" class="btn" @click="answerQuestion(null)">{{ t("Cancel") }}</button>
          <button type="button" class="btn danger" @click="answerQuestion('replace')">{{ t("Replace") }}</button>
          <button ref="keepBoth" type="button" class="btn primary" @click="answerQuestion('keepBoth')">{{ t("Keep Both") }}</button>
        </div>
      </div>
    </div>
    <p class="sr" role="status" aria-live="polite">{{ exportStep.announcement }}</p>
  </div>
</template>
