<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import HelpButton from "../../components/HelpButton.vue";
import { stepTopic } from "../../logic/help";
import { nextStep, stepTitle } from "../../logic/workflow";
import { showStep } from "../../state";
import { analyze, chooseMetric, excludeBeyond, excludeMarked, resumeAnalysis, showAll, stopAnalysis, METRIC_CHOICES } from "../state";
import type { Metric } from "../types";

// The bar above the chart (Swift `AnalyzeTopBar`): which measurement the chart shows, the summary, the analysis's progress with Stop and
// Resume, leaving the marked frames out, and the way on.
const next = computed(() => nextStep("analyze"));
const status = computed(() => analyze.status);
const summary = computed(() => analyze.table?.summary.text ?? "");
const LABELS: Record<Metric, () => string> = {
  stars: () => t("Stars"),
  fwhm: () => t("FWHM"),
  roundness: () => t("Roundness"),
  signal: () => t("Signal"),
  background: () => t("Background"),
};
const progress = computed(() => t("Analyzing %lld of %lld", Math.min(status.value.total, status.value.done + 1), status.value.total));
const blocked = computed(() => (status.value.blockedBy === "stack" ? t("The stack is running; the analysis waits.") : status.value.blockedBy === "queue" ? t("The stack queue is stacking this project; the analysis waits.") : null));
const toExclude = computed(() => analyze.table?.toExclude ?? 0);
</script>

<template>
  <div class="bar">
    <div class="seg" role="radiogroup" :aria-label="t('Chart')">
      <button v-for="metric in METRIC_CHOICES" :key="metric" type="button" role="radio" :class="{ on: analyze.metric === metric }" :aria-checked="analyze.metric === metric" @click="chooseMetric(metric)">{{ LABELS[metric]() }}</button>
    </div>
    <span class="muted summary" :title="summary">{{ summary }}</span>
    <span v-if="status.analyzing && status.total > 0" class="progress" role="status" aria-live="polite">
      {{ progress }}
      <progress :value="status.done" :max="status.total" :aria-label="progress"></progress>
      <button type="button" class="btn" :title="t('Stop measuring the lights. What is measured so far is kept; Resume Analysis goes on.')" @click="stopAnalysis()">{{ t("Stop") }}</button>
    </span>
    <span v-else-if="status.stopped" class="progress" role="status">
      {{ t("Analysis stopped") }}
      <button type="button" class="btn" @click="resumeAnalysis()">{{ t("Resume Analysis") }}</button>
    </span>
    <span v-else-if="blocked" class="muted" role="status">{{ blocked }}</span>
    <span class="grow"></span>
    <button v-if="analyze.table?.isReview" type="button" class="btn" @click="showAll()">{{ t("Show All") }}</button>
    <button v-if="analyze.limit !== null && analyze.beyond.length > 0" type="button" class="btn" @click="excludeBeyond()">{{ t("Exclude %lld Beyond Limit", analyze.beyond.length) }}</button>
    <button type="button" class="btn" :disabled="toExclude === 0" @click="excludeMarked()">{{ t("Exclude All Marked") }}</button>
    <HelpButton :topic="stepTopic('analyze')" :label="t('Help for the %@ step', stepTitle('analyze'))" />
    <button v-if="next" type="button" class="btn primary" @click="showStep(next)">{{ t("Next: %@", stepTitle(next)) }}</button>
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s-8);
  padding: var(--s-8) var(--s-12);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
  min-width: 0;
}
.summary {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.muted {
  color: var(--muted);
}
.progress {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  color: var(--accent-ink);
  white-space: nowrap;
}
progress {
  width: 120px;
}
.grow {
  flex: 1;
}
/* A button keeps its size; when the bar is too narrow the row breaks and Next stays whole. */
.bar > .btn {
  flex: none;
}
</style>
