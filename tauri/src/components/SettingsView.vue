<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { emit } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../i18n";
import { computeCores, errorText } from "../api";
import * as framesApi from "../frames/api";
import FramesQuestions from "../frames/components/FramesQuestions.vue";
import { askDeleteLibrary, changeLibraryFolder } from "../frames/library";
import type { Library } from "../frames/types";
import "../frames/frames.css";
import { APPEARANCES } from "../logic/theme";
import { TEXT_SIZES } from "../logic/scale";
import { appearanceLabel, computeThreadChoices, languageChoices, MOSAIC_MEMORY_GB, PREVIEW_DIMENSIONS, abbreviatePath, type Language, type Settings } from "../logic/settings";
import { TEXTS } from "../logic/texts";
import { saveSetting, startApp } from "../projectState";
import { state } from "../state";
import type { Appearance } from "../logic/theme";

// The settings window (SIDEREA-250, ⌘, / Ctrl+,): its own window, so the image windows stay as they are. Every control saves at once;
// Rust answers with the settings as it kept them and the other windows follow (`settings-changed`).
const T = TEXTS.settings;

onMounted(() => void startApp(false));
function onKey(event: KeyboardEvent): void {
  if (event.key === "Escape") window.close();
}
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));

const set = <K extends keyof Settings>(key: K, value: Settings[K]): void => void saveSetting({ [key]: value } as Partial<Settings>);
const target = (event: Event): HTMLInputElement | HTMLSelectElement => event.target as HTMLInputElement | HTMLSelectElement;

async function choose(key: "graxpertPath" | "graxpertExchangeFolder", directory: boolean): Promise<void> {
  const chosen = await open({ directory, multiple: false });
  if (typeof chosen === "string") set(key, chosen);
}

// The master library (SIDEREA-219, 257): a new folder asks what happens to the masters, and deleting the library asks first. The Frames step
// of the main window is told, so a page that shows the library follows.
const library = ref<Library | null>(null);
const libraryError = ref<string | null>(null);
async function loadLibrary(): Promise<void> {
  library.value = await framesApi.library().catch(() => null);
}
onMounted(() => void loadLibrary());
watch(() => state.settings.masterLibraryFolder, () => void loadLibrary());

async function libraryChanged(): Promise<void> {
  await loadLibrary();
  await emit("master-library-changed").catch(() => undefined);
}
async function moveLibrary(folder: string | null): Promise<void> {
  libraryError.value = null;
  if (!library.value) await loadLibrary();
  if (!library.value) return;
  try {
    await changeLibraryFolder(library.value, folder);
  } catch (error) {
    libraryError.value = errorText(error);
  }
  await libraryChanged();
}
async function chooseLibrary(): Promise<void> {
  const chosen = await open({ title: t("Choose the folder for the master library"), directory: true, multiple: false });
  if (typeof chosen === "string") await moveLibrary(chosen);
}
function deleteLibrary(): void {
  if (!library.value) return;
  libraryError.value = null;
  askDeleteLibrary(library.value, async (error) => {
    if (error) libraryError.value = errorText(error);
    await libraryChanged();
  });
}
const canDeleteLibrary = (): boolean => library.value !== null && (library.value.holdsLibrary || library.value.masters.count > 0);

// Compute threads (SIDEREA-256): Automatic, then 1 up to the cores of this machine (or the saved number, when it came from a bigger one).
const cores = ref(1);
onMounted(() => void computeCores().then((count) => (cores.value = count)).catch(() => undefined));
const threadChoices = computed(() => computeThreadChoices(Math.max(cores.value, state.settings.computeThreads ?? 0)));
const setThreads = (value: string): void => set("computeThreads", value === "auto" ? null : Number(value));

const shown = (path: string | null): string => (path === null ? T.none : abbreviatePath(path, state.home));
</script>

<template>
  <main class="settings" aria-labelledby="settings-title">
    <h1 id="settings-title">{{ T.title }}</h1>

    <section aria-labelledby="g-appearance">
      <h2 id="g-appearance">{{ T.appearanceGroup }}</h2>
      <label class="row">
        <span>{{ T.appearance }}</span>
        <select class="menu" :value="state.settings.appearance" @change="set('appearance', target($event).value as Appearance)">
          <option v-for="appearance in APPEARANCES" :key="appearance" :value="appearance">{{ appearanceLabel(appearance) }}</option>
        </select>
      </label>
      <label class="row">
        <span>{{ T.textSize }}</span>
        <select class="menu" :value="state.settings.textSizePercent" @change="set('textSizePercent', Number(target($event).value))">
          <option v-for="percent in TEXT_SIZES" :key="percent" :value="percent">{{ T.percent(percent) }}</option>
        </select>
      </label>
      <label class="row">
        <span>{{ T.language }}</span>
        <select class="menu" :value="state.settings.language" @change="set('language', target($event).value as Language)">
          <option v-for="language in languageChoices()" :key="language.value" :value="language.value">{{ language.label }}</option>
        </select>
      </label>
    </section>

    <section aria-labelledby="g-images">
      <h2 id="g-images">{{ T.imagesGroup }}</h2>
      <label class="check"><input type="checkbox" :checked="state.settings.autoStretchOnOpen" @change="set('autoStretchOnOpen', ($event.target as HTMLInputElement).checked)" />{{ T.autoStretchOnOpen }}</label>
      <label class="check"><input type="checkbox" :checked="state.settings.linkChannelsOnOpen" @change="set('linkChannelsOnOpen', ($event.target as HTMLInputElement).checked)" />{{ T.linkChannelsOnOpen }}</label>
      <label class="check"><input type="checkbox" :checked="state.settings.livePreview" @change="set('livePreview', ($event.target as HTMLInputElement).checked)" />{{ T.livePreview }}</label>
      <label class="row">
        <span>{{ T.livePreviewMaxDimension }}</span>
        <select class="menu" :value="state.settings.livePreviewMaxDimension" :disabled="!state.settings.livePreview" @change="set('livePreviewMaxDimension', Number(target($event).value))">
          <option v-for="size in PREVIEW_DIMENSIONS" :key="size" :value="size">{{ T.pixels(size) }}</option>
        </select>
      </label>
      <label class="check"><input type="checkbox" :checked="state.settings.histogramLogScale" @change="set('histogramLogScale', ($event.target as HTMLInputElement).checked)" />{{ T.histogramLogScale }}</label>
      <label class="check"><input type="checkbox" :checked="state.settings.showResourceUsage" @change="set('showResourceUsage', ($event.target as HTMLInputElement).checked)" />{{ T.showResourceUsage }}</label>
    </section>

    <section aria-labelledby="g-stacking">
      <h2 id="g-stacking">{{ T.stackingGroup }}</h2>
      <div class="row">
        <span id="master-label">{{ T.masterLibraryFolder }}</span>
        <span class="path mono" :title="state.settings.masterLibraryFolder ?? ''">{{ shown(state.settings.masterLibraryFolder) }}</span>
        <button class="btn" aria-describedby="master-label" @click="chooseLibrary()">{{ T.choose }}</button>
        <button class="btn" :disabled="state.settings.masterLibraryFolder === null" @click="moveLibrary(null)">{{ T.reset }}</button>
      </div>
      <div class="row">
        <span id="delete-library-label">{{ t("Delete Library") }}</span>
        <button class="btn danger" aria-describedby="delete-library-label" :disabled="!canDeleteLibrary()" @click="deleteLibrary()">{{ t("Delete Library…") }}</button>
      </div>
      <p v-if="libraryError" class="error" role="alert">{{ libraryError }}</p>
      <label v-if="state.viewerAvailable" class="check"><input type="checkbox" :checked="state.settings.mirrorResults" @change="set('mirrorResults', ($event.target as HTMLInputElement).checked)" />{{ T.mirrorResults }}</label>
      <label class="row">
        <span>{{ T.computeThreads }}</span>
        <select class="menu" aria-describedby="compute-threads-note" :value="state.settings.computeThreads ?? 'auto'" @change="setThreads(target($event).value)">
          <option value="auto">{{ T.none }}</option>
          <option v-for="count in threadChoices" :key="count" :value="count">{{ count }}</option>
        </select>
      </label>
      <p id="compute-threads-note" class="note">{{ T.computeThreadsNote }}</p>
      <label class="row">
        <span>{{ T.mosaicMemory }}</span>
        <select class="menu" :value="state.settings.mosaicMemoryGB" @change="set('mosaicMemoryGB', Number(target($event).value))">
          <option v-for="size in MOSAIC_MEMORY_GB" :key="size" :value="size">{{ T.gigabytes(size) }}</option>
        </select>
      </label>
    </section>

    <section aria-labelledby="g-tools">
      <h2 id="g-tools">{{ T.toolsGroup }}</h2>
      <div class="row">
        <span id="graxpert-label">{{ T.graxpertPath }}</span>
        <span class="path mono" :title="state.settings.graxpertPath ?? ''">{{ shown(state.settings.graxpertPath) }}</span>
        <button class="btn" aria-describedby="graxpert-label" @click="choose('graxpertPath', false)">{{ T.choose }}</button>
        <button class="btn" :disabled="state.settings.graxpertPath === null" @click="set('graxpertPath', null)">{{ T.reset }}</button>
      </div>
      <div class="row">
        <span id="exchange-label">{{ T.graxpertExchangeFolder }}</span>
        <span class="path mono" :title="state.settings.graxpertExchangeFolder ?? ''">{{ shown(state.settings.graxpertExchangeFolder) }}</span>
        <button class="btn" aria-describedby="exchange-label" @click="choose('graxpertExchangeFolder', true)">{{ T.choose }}</button>
        <button class="btn" :disabled="state.settings.graxpertExchangeFolder === null" @click="set('graxpertExchangeFolder', null)">{{ T.reset }}</button>
      </div>
    </section>
    <FramesQuestions />
  </main>
</template>

<style scoped>
.settings {
  height: 100%;
  overflow-y: auto;
  padding: var(--s-16) var(--s-24);
  background: var(--bg);
  display: flex;
  flex-direction: column;
  gap: var(--s-16);
}
h1 {
  margin: 0;
  font-size: var(--fs-xl);
}
section {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding: var(--s-12) var(--s-16);
  background: var(--panel);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-l);
}
h2 {
  margin: 0;
  font-size: var(--fs);
  color: var(--muted);
}
.row {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  min-height: var(--h-field);
}
.row > span:first-child {
  flex: 1;
  min-width: 0;
}
.path {
  flex: 2;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--muted);
  text-align: right;
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  min-height: var(--h-field);
}
.btn.danger {
  border-color: var(--danger);
  color: var(--danger);
}
.error {
  margin: 0;
  color: var(--danger);
}
.note {
  margin: 0;
  color: var(--muted);
  font-size: var(--fs-s);
}
</style>
