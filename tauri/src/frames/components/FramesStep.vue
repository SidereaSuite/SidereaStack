<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import { platform } from "../../commands";
import { openFile, showHeaderOf, showStep, state as app } from "../../state";
import { errorText } from "../../api";
import * as api from "../api";
import { revealKey } from "../logic/reveal";
import "../frames.css";
import { adoptProject as adoptAnalyze, reviewFrames } from "../../analyze/state";
import {
  adoptProject,
  addFoldersDialog,
  addFramesDialog,
  edit,
  frames,
  locateMissing,
  menuFor,
  refresh,
  removeFrames,
  selectedUrls,
  startFrames,
} from "../state";
import type { FrameMenu } from "../types";
import CalibrationDialog from "./CalibrationDialog.vue";
import FramePreview from "./FramePreview.vue";
import FramesMenu, { type MenuEntry } from "./FramesMenu.vue";
import FramesSidebar from "./FramesSidebar.vue";
import FramesTable from "./FramesTable.vue";
import FramesTopBar from "./FramesTopBar.vue";
import MastersPage from "./MastersPage.vue";
import NameDialog from "./NameDialog.vue";
import SessionManagerDialog from "./SessionManagerDialog.vue";
import ValidityDialog from "./ValidityDialog.vue";

// The Frames step (SIDEREA-257), the window Swift's `FramesStepView` is: the sidebar, the bar and the table with the preview of the selected
// frame, or one of the master pages. Rust holds the project; this shows it and asks Rust for every change.
const menu = ref<{ x: number; y: number; entries: MenuEntry[]; label: string } | null>(null);
const mosaic = computed(() => frames.snapshot.mosaic);

onMounted(async () => {
  adoptProject(app.project?.path ?? null);
  await startFrames();
  await refresh();
});
// Another project is another set of frames: what the window knew goes.
watch(() => app.project?.path ?? null, (path) => {
  adoptProject(path);
  void refresh();
});

const hasFrames = computed(() => frames.snapshot.total > 0);
const placement = computed(() => frames.previewPlacement);
const horizontal = computed(() => placement.value === "left" || placement.value === "right");
const previewFirst = computed(() => placement.value === "left" || placement.value === "top");

function showMenu(x: number, y: number, entries: MenuEntry[], label: string): void {
  menu.value = { x, y, entries, label };
}

/** The menu of the selected frames: where they go, which session, left out of the stack, removed. */
async function frameMenu(x: number, y: number): Promise<void> {
  const urls = selectedUrls();
  if (urls.length === 0) return;
  const answer = await menuFor(urls);
  if (!answer) return;
  showMenu(x, y, entriesOf(answer, urls), t("%lld frames", answer.count));
}

function entriesOf(answer: FrameMenu, urls: string[]): MenuEntry[] {
  const entries: MenuEntry[] = [];
  for (const target of answer.groups) {
    entries.push({ kind: "item", label: t("Move to %@", target.name), disabled: target.disabled, run: () => void edit({ kind: "move", urls, group: target.group }) });
  }
  entries.push({ kind: "separator" }, { kind: "heading", label: answer.mode === "several" ? t("files.menu.sessions") : t("files.menu.session") });
  if (answer.offersAllSessions) {
    entries.push({ kind: "item", label: t("All Sessions"), checked: answer.allSessionsIsCurrent, run: () => void edit({ kind: "assignSession", urls, scope: "all" }) });
  }
  for (const session of answer.sessions) {
    entries.push({ kind: "item", label: session.title, checked: session.isCurrent && !session.isMixed, mixed: session.isMixed, run: () => void edit({ kind: "chooseSession", urls, session: session.id }) });
  }
  if (answer.mode === "single") {
    entries.push(
      { kind: "item", label: t("New Session…"), run: () => (frames.newSession = { urls }) },
      { kind: "item", label: t("Back to Automatic Session"), disabled: !answer.canReturnToNight, run: () => void edit({ kind: "useNightOfCapture", urls }) },
    );
  }
  if (answer.offersTiles) {
    // The tile of a mosaic (SIDEREA-259): by hand, which beats the position of the light, or back to automatic.
    entries.push({ kind: "separator" }, { kind: "heading", label: t("Tile") });
    for (const tile of answer.tiles) {
      entries.push({ kind: "item", label: tile.title, checked: tile.isCurrent, run: () => void edit({ kind: "setTile", urls, tile: tile.id }) });
    }
    entries.push({ kind: "item", label: t("Automatic"), checked: answer.automaticTileIsCurrent, run: () => void edit({ kind: "setTile", urls, tile: null }) });
  }
  entries.push({ kind: "separator" }, { kind: "item", label: answer.excludesAll ? t("Include in Stack") : t("Exclude from Stack"), run: () => void edit({ kind: "setExcluded", urls, excluded: !answer.excludesAll }) });
  if (answer.keepAnyway.length > 0) entries.push({ kind: "item", label: t("Keep Anyway"), run: () => void edit({ kind: "setKept", urls: answer.keepAnyway, kept: true }) });
  if (answer.removeKeep.length > 0) entries.push({ kind: "item", label: t("Remove Keep"), run: () => void edit({ kind: "setKept", urls: answer.removeKeep, kept: false }) });
  if (answer.lights > 1) entries.push({ kind: "item", label: t("Review Selected Frames"), run: () => reviewInAnalyze(urls) });
  if (urls.length === 1) {
    entries.push(
      { kind: "item", label: t("Open as Image"), disabled: answer.existing.length === 0, run: () => void openAsImage(urls[0]) },
      { kind: "item", label: t("Show File Header…"), disabled: !answer.canShowHeader, run: () => showHeaderOf(urls[0]) },
    );
  }
  entries.push({ kind: "separator" }, { kind: "item", label: t(revealKey(platform)), disabled: answer.existing.length === 0, run: () => void reveal(answer.existing) });
  if (answer.hasMissingFrames) entries.push({ kind: "item", label: t("Locate Missing Frames…"), run: () => void locateMissing() });
  entries.push({ kind: "item", label: t("Remove from Project"), run: () => void removeFrames(urls) });
  return entries;
}

/** Shows the files in the file manager; a failure goes to the message line of the step. */
async function reveal(paths: string[]): Promise<void> {
  try {
    await api.reveal(paths);
  } catch (error) {
    frames.message = errorText(error);
  }
}

/** Opens a frame as an image window, as if its file had been dropped on the window, and goes to the first step that shows the canvas. */
/** Shows only the selected lights in the Analyze step (they are measured there, the table lists nothing else). */
function reviewInAnalyze(urls: string[]): void {
  adoptAnalyze(app.project?.path ?? null);
  reviewFrames(urls);
  showStep("analyze");
}

async function openAsImage(url: string): Promise<void> {
  await openFile(url);
  if (!app.error) showStep("linear");
}

async function createSession(name: string): Promise<void> {
  const dialog = frames.newSession;
  frames.newSession = null;
  if (dialog) await edit({ kind: "createSession", name, urls: dialog.urls });
}
async function renameSession(name: string): Promise<void> {
  const dialog = frames.renameSession;
  frames.renameSession = null;
  if (dialog) await edit({ kind: "renameSession", id: dialog.id, name });
}
</script>

<template>
  <div class="step" :class="{ dropping: app.dropping }" role="region" :aria-label="t('Frames')">
    <FramesSidebar @menu="showMenu" @calibration="frames.calibrationOpen = true" @manage="frames.sessionsOpen = { selected: null }" />
    <main class="centre">
      <template v-if="frames.page === 'frames'">
        <FramesTopBar />
        <p v-if="frames.message" class="message" role="alert">
          <span>{{ frames.message }}</span>
          <button type="button" class="fr-btn-ghost" :aria-label="t('Close')" @click="frames.message = null">×</button>
        </p>
        <div v-if="!hasFrames && !frames.snapshot.importing" class="empty">
          <h2>{{ t("No frames yet") }}</h2>
          <p class="fr-muted">{{ t("Add FITS or camera RAW files or folders, or drop them here. They are sorted by their IMAGETYP or folder name.") }}</p>
          <div class="actions">
            <button type="button" class="btn primary" @click="addFramesDialog()">{{ t("Add Frames…") }}</button>
            <button type="button" class="btn" @click="addFoldersDialog()">{{ t("Add Folders…") }}</button>
          </div>
        </div>
        <div v-else class="split" :class="{ horizontal, reversed: previewFirst }">
          <div class="half"><FramesTable :mosaic="mosaic" @menu="frameMenu" @open="openAsImage" /></div>
          <div class="half"><FramePreview /></div>
        </div>
      </template>
      <MastersPage v-else-if="frames.page === 'projectMasters'" kind="project" />
      <MastersPage v-else kind="library" />
    </main>

    <FramesMenu v-if="menu" :x="menu.x" :y="menu.y" :entries="menu.entries" :label="menu.label" @close="menu = null" />
    <NameDialog
      v-if="frames.newSession"
      :title="t('New Session')"
      :message="t('The selected frames move into a new, empty session with this name.')"
      initial=""
      :confirm="t('Create')"
      @done="createSession"
      @close="frames.newSession = null"
    />
    <NameDialog
      v-if="frames.renameSession"
      :title="t('Rename Session')"
      :message="t('An empty name goes back to the date of the session. The session keeps its identity: nothing is calculated again.')"
      :initial="frames.renameSession.name"
      :placeholder="frames.renameSession.placeholder"
      :can-be-empty="frames.renameSession.canBeEmpty"
      :confirm="t('Rename')"
      @done="renameSession"
      @close="frames.renameSession = null"
    />
    <CalibrationDialog v-if="frames.calibrationOpen" @close="frames.calibrationOpen = false" />
    <SessionManagerDialog v-if="frames.sessionsOpen" @close="frames.sessionsOpen = null" />
    <ValidityDialog v-if="frames.validity" />
  </div>
</template>

<style scoped>
.step {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  background: var(--bg);
}
.step.dropping {
  outline: var(--focus-w) dashed var(--accent);
  outline-offset: calc(-1 * var(--focus-w));
}
.centre {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.message {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  margin: 0;
  padding: var(--s-6) var(--s-12);
  color: var(--danger);
  background: var(--panel);
  border-bottom: var(--hairline) solid var(--line);
  white-space: pre-line;
}
.message span {
  flex: 1;
}
.empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--s-8);
  padding: var(--s-24);
  text-align: center;
  background: var(--panel);
}
.empty h2 {
  margin: 0;
  font-size: var(--fs-l);
}
.empty p {
  margin: 0;
  max-width: 460px;
  line-height: var(--lh-text);
}
.actions {
  display: flex;
  gap: var(--s-8);
  margin-top: var(--s-8);
}
.split {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.split.reversed {
  flex-direction: column-reverse;
}
.split.horizontal {
  flex-direction: row;
}
.split.horizontal.reversed {
  flex-direction: row-reverse;
}
.half {
  flex: 1 1 0;
  min-width: 0;
  min-height: 0;
  border-top: var(--hairline) solid var(--line);
}
.horizontal .half + .half,
.horizontal .half:first-child {
  border-top: 0;
}
.horizontal .half:first-child {
  border-left: var(--hairline) solid var(--line);
}
</style>
