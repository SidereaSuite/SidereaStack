<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { t } from "../../i18n";
import { barWidth, clockText, percentText } from "../logic/format";
import { durationText, stepFraction } from "../logic/run";
import { saveRejectionMap, stack } from "../state";

// The progress of a run (Swift `StackingProgress`): the steps with their frames, the alignment of each frame, the masters that were built,
// the log with its times, and what the run ended with. The window gets state from Rust at most five times a second; the log follows by
// increments. The progress bars are plain bars for the eye: only the start and the ends of the run are spoken (the live region below).
const run = computed(() => stack.run);
const log = ref<HTMLElement | null>(null);

watch(
  () => stack.log.length,
  async () => {
    if (!stack.followLog) return;
    await nextTick();
    if (log.value) log.value.scrollTop = log.value.scrollHeight;
  },
);

const ending = computed(() => {
  const state = run.value;
  if (!state) return "";
  switch (state.phase) {
    case "done": return t("Done in %@", durationText(state.durationSeconds ?? 0));
    case "failed": return t("Failed: %@", state.message ?? "");
    case "cancelled": return t("Cancelled");
    case "saving": return t("Saving…");
    default: return "";
  }
});
const statusName = (status: string): string =>
  status === "reference" ? t("Reference") : status === "aligned" ? t("Aligned") : status === "notMatched" ? t("Not matched") : t("Stars counted");
const signed = (value: number, digits: number): string => (value >= 0 ? "+" : "−") + Math.abs(value).toFixed(digits);
/** The transform in words, for a tooltip (Swift `AlignmentFrame.detailText`). */
function detail(row: { shiftX: number | null; shiftY: number | null; rotation: number | null; scale: number | null }): string {
  if (row.shiftX === null || row.shiftY === null || row.rotation === null || row.scale === null) return "";
  return t("Shift %+.1f, %+.1f px · rotation %+.3f° · scale %.5f", signed(row.shiftX, 1), signed(row.shiftY, 1), signed(row.rotation, 3), row.scale.toFixed(5));
}
function mapName(map: { filter: string | null; variant: string | null }): string {
  return [t("Rejection Map"), map.filter, map.variant].filter(Boolean).join(" ");
}
</script>

<template>
  <section v-if="run && run.phase !== 'idle'" class="run" :aria-label="t('Progress')">
    <p class="sr" role="status" aria-live="polite">{{ stack.announcement }}</p>
    <header>
      <div class="overall" role="progressbar" :aria-label="t('Stack')" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="Math.round(run.overall * 100)">
        <div class="fill" :style="{ width: barWidth(run.overall) }"></div>
      </div>
      <span class="mono">{{ percentText(run.overall) }}</span>
      <strong v-if="ending" class="ending" :class="run.phase">{{ ending }}</strong>
    </header>
    <div class="columns">
      <ol class="steps" :aria-label="t('Progress')">
        <li v-for="step in run.steps" :key="step.logName" :class="{ current: run.currentStep === step.logName }">
          <span class="label">{{ step.title ?? step.logName }}</span>
          <span class="mono muted">{{ step.completed }} / {{ step.total }}</span>
          <div class="bar" role="progressbar" :aria-label="step.title ?? step.logName" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="Math.round(stepFraction(step) * 100)">
            <div class="fill" :style="{ width: barWidth(stepFraction(step)) }"></div>
          </div>
        </li>
      </ol>
      <div class="side">
        <table v-if="stack.alignments.length > 0" class="alignment">
          <caption>{{ t("Alignment") }}</caption>
          <thead><tr><th scope="col">{{ t("Frame") }}</th><th scope="col">{{ t("Stars") }}</th><th scope="col">{{ t("Matched") }}</th><th scope="col">{{ t("Status") }}</th></tr></thead>
          <tbody>
            <tr v-for="row in stack.alignments" :key="row.path">
              <th scope="row" :title="row.path">{{ row.name }}</th>
              <td class="mono">{{ row.stars }}</td>
              <td class="mono" :title="detail(row)">{{ row.matched ?? "–" }}</td>
              <td>{{ statusName(row.status) }}</td>
            </tr>
          </tbody>
        </table>
        <ul v-if="run.builtMasters.length > 0" class="built" :aria-label="t('Built masters')">
          <li v-for="master in run.builtMasters" :key="master.title">{{ master.title }} <span class="muted">{{ t("%lld frames", master.frameCount) }}</span></li>
        </ul>
        <ul v-if="stack.skipped.length > 0" class="skipped">
          <li v-for="row in stack.skipped" :key="row.path" :title="row.path">{{ t("Skipped %@: %@", row.name, row.reason) }}</li>
        </ul>
        <ul v-if="run.warnings.length > 0" class="warnings">
          <li v-for="(warning, index) in run.warnings" :key="index">{{ warning }}</li>
        </ul>
        <div v-if="run.rejectionMaps.length > 0" class="maps">
          <button v-for="map in run.rejectionMaps" :key="map.index" type="button" class="btn" @click="saveRejectionMap(map.index, mapName(map))">{{ t("Save Rejection Map…") }}<span v-if="run.rejectionMaps.length > 1" class="muted"> ({{ mapName(map) }})</span></button>
        </div>
      </div>
    </div>
    <div class="logbar">
      <h3>{{ t("Log") }}</h3>
      <label class="check"><input v-model="stack.followLog" type="checkbox" />{{ t("Follow log") }}</label>
    </div>
    <div ref="log" class="log mono" role="log" tabindex="0" :aria-label="t('Log')">
      <div v-for="(line, index) in stack.log" :key="index" class="line"><span class="muted">{{ clockText(line.at) }}</span> {{ line.text }}</div>
    </div>
  </section>
</template>

<style scoped>
.run {
  /* Grows with the window, so a large text size still shows every step (the columns scroll if it is not enough). */
  height: clamp(250px, 36vh, 480px);
  flex: none;
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
  padding: var(--s-8) var(--s-12);
  background: var(--panel);
  border-top: var(--hairline) solid var(--line);
  min-height: 0;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  margin: 0;
}
header {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.overall {
  flex: 1;
  height: 8px;
  background: var(--field);
  border-radius: var(--r-pill);
  overflow: hidden;
}
.fill {
  height: 100%;
  background: var(--accent);
}
.ending.failed {
  color: var(--danger);
}
.ending.done {
  color: var(--ok);
}
.columns {
  display: flex;
  gap: var(--s-16);
  min-height: 0;
  flex: 1;
  overflow: auto;
}
.steps {
  list-style: none;
  margin: 0;
  padding: 0;
  width: 18rem;
  flex: none;
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.steps li {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 0 var(--s-8);
}
.steps li.current .label {
  font-weight: var(--fw-strong);
}
.bar {
  grid-column: 1 / -1;
  height: 4px;
  background: var(--field);
  border-radius: var(--r-pill);
  overflow: hidden;
}
.side {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
}
.alignment {
  border-collapse: collapse;
  font-size: var(--fs-s);
}
.alignment caption {
  text-align: left;
  color: var(--muted);
}
.alignment th,
.alignment td {
  text-align: left;
  padding: 0 var(--s-8) 0 0;
  font-weight: normal;
}
.skipped,
.warnings,
.built {
  list-style: none;
  margin: 0;
  padding: 0;
  font-size: var(--fs-s);
}
.warnings {
  color: var(--warning);
}
.logbar {
  display: flex;
  align-items: center;
  gap: var(--s-12);
}
.logbar h3 {
  margin: 0;
  font-size: var(--fs);
  color: var(--muted);
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-6);
}
.log {
  height: 5.5rem;
  flex: none;
  overflow: auto;
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  padding: var(--s-4) var(--s-8);
  font-size: var(--fs-s);
  user-select: text;
  -webkit-user-select: text;
}
.muted {
  color: var(--muted);
}
</style>
