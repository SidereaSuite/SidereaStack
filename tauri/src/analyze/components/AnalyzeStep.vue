<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import { platform } from "../../commands";
import { openFile, showStep, state as app } from "../../state";
import { revealKey } from "../../frames/logic/reveal";
import { reveal } from "../../frames/api";
import FramesMenu, { type MenuEntry } from "../../frames/components/FramesMenu.vue";
import "../../frames/frames.css";
import "../analyze.css";
import { adoptProject, analyze, leaveAnalyze, menuFor, refresh, selectedUrls, setExcluded, setKept, setReference, startAnalyze } from "../state";
import AnalyzePreview from "./AnalyzePreview.vue";
import AnalyzeTable from "./AnalyzeTable.vue";
import AnalyzeTopBar from "./AnalyzeTopBar.vue";
import AnalyzeTransport from "./AnalyzeTransport.vue";
import ContentPanel from "./ContentPanel.vue";
import NightChart from "./NightChart.vue";

// The Analyze step (Swift `AnalyzeStepView`): the chart over the table and the preview. Rust measures the lights on a thread of its own
// and tells this window as each one is done; the window stays usable meanwhile.
const menu = ref<{ x: number; y: number; entries: MenuEntry[]; label: string } | null>(null);

onMounted(async () => {
  adoptProject(app.project?.path ?? null);
  await startAnalyze();
});
onBeforeUnmount(() => leaveAnalyze());
watch(() => app.project?.path ?? null, (path) => {
  adoptProject(path);
  void refresh();
});

const hasLights = computed(() => analyze.status.hasLights);

async function openAsImage(url: string): Promise<void> {
  await openFile(url);
  if (!app.error) showStep("linear");
}

async function frameMenu(x: number, y: number): Promise<void> {
  const urls = selectedUrls();
  if (urls.length === 0) return;
  const answer = await menuFor(urls);
  if (!answer) return;
  const entries: MenuEntry[] = [{ kind: "item", label: answer.excludesAll ? t("Include in Stack") : t("Exclude from Stack"), run: () => void setExcluded(urls, !answer.excludesAll) }];
  if (answer.keep.length > 0) entries.push({ kind: "item", label: t("Keep Anyway"), run: () => void setKept(answer.keep, true) });
  if (answer.unkeep.length > 0) entries.push({ kind: "item", label: t("Remove Keep"), run: () => void setKept(answer.unkeep, false) });
  if (urls.length === 1) {
    entries.push({ kind: "separator" });
    if (answer.useAsReference) {
      const item = answer.useAsReference;
      entries.push({ kind: "item", label: t("Use as Reference"), disabled: !item.enabled, run: () => void setReference(urls[0]) });
      if (!item.enabled && item.reason) entries.push({ kind: "heading", label: item.reason });
    }
    if (answer.automaticReference) entries.push({ kind: "item", label: t("Automatic Reference"), run: () => void setReference(null) });
    entries.push({ kind: "item", label: t("Open as Image"), disabled: answer.existing.length === 0, run: () => void openAsImage(urls[0]) });
    entries.push({ kind: "item", label: t(revealKey(platform)), disabled: answer.existing.length === 0, run: () => void reveal(answer.existing) });
  }
  menu.value = { x, y, entries, label: t("%lld frames", urls.length) };
}
</script>

<template>
  <div class="analyze-step">
    <AnalyzeTopBar />
    <p v-if="analyze.message" class="analyze-message" role="alert">{{ analyze.message }}</p>
    <div v-if="!hasLights" class="analyze-empty">
      <h2>{{ t("No lights to analyze") }}</h2>
      <p>{{ t("Add light frames in the Frames step. They are measured here as soon as they are in the project.") }}</p>
      <button type="button" class="btn primary" @click="showStep('frames')">{{ t("Edit in Frames") }}</button>
    </div>
    <div v-else class="analyze-split">
      <NightChart />
      <div class="analyze-lower">
        <AnalyzeTable @menu="frameMenu" @open="openAsImage" />
        <div class="analyze-right">
          <AnalyzePreview />
          <ContentPanel />
          <AnalyzeTransport />
        </div>
      </div>
    </div>
    <FramesMenu v-if="menu" :x="menu.x" :y="menu.y" :entries="menu.entries" :label="menu.label" @close="menu = null" />
    <p class="sr" role="status" aria-live="polite">{{ analyze.announcement }}</p>
  </div>
</template>

<style scoped>
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  margin: 0;
}
</style>
