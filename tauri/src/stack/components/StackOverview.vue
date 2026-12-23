<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import { showStep } from "../../state";
import { change, isRunning, stack } from "../state";
import type { MasterRowDto, Severity } from "../types";
import MosaicSection from "./MosaicSection.vue";
import ResultsList from "./ResultsList.vue";

// What the run will stack (Swift `StackStepView`'s overview): the frames, the checks that can stop it, the nights and where their calibration
// comes from, the masters the run takes, and the results of earlier runs. Read-only; the settings column and the top bar change things.
const overview = computed(() => stack.overview);
const locked = computed(() => isRunning());
const ICON: Record<Severity, string> = { error: "✕", warning: "!", info: "i" };
const SEVERITY_NAME: Record<Severity, () => string> = { error: () => t("Error"), warning: () => t("Warning"), info: () => t("Note") };

const errors = computed(() => overview.value?.checks.filter((check) => check.severity === "error").length ?? 0);
const warnings = computed(() => overview.value?.checks.filter((check) => check.severity === "warning").length ?? 0);

function frameLine(count: number, excluded: number): string {
  return excluded > 0 ? t("%lld (%lld excluded)", count, excluded) : String(count);
}
const slotRows = (rows: MasterRowDto[]): MasterRowDto[] => rows;
</script>

<template>
  <div v-if="overview" class="overview">
    <section v-if="overview.summary.stackedCount === 0 && !overview.mastersOnly" class="empty">
      <h2>{{ t("Nothing to stack yet") }}</h2>
      <p class="muted">{{ t("Add frames, or put excluded ones back, in the Frames step.") }}</p>
      <button type="button" class="btn primary" @click="showStep('frames')">{{ t("Edit in Frames") }}</button>
    </section>
    <template v-else>
      <section>
        <h3>{{ t("Frames") }}</h3>
        <dl class="frames">
          <template v-for="group in overview.summary.groups" :key="group.group">
            <dt>{{ group.title }}</dt>
            <dd class="mono">{{ frameLine(group.count, group.excluded) }}</dd>
          </template>
        </dl>
        <p v-if="overview.summary.format" class="muted">
          {{ overview.summary.format.colors === "mono" ? t("Mono") : overview.summary.format.pattern ?? "RGB" }} · {{ overview.summary.format.size }}
        </p>
        <ul v-if="overview.summary.filters.length > 1 || overview.summary.filters[0]?.filter" class="filters">
          <li v-for="filter in overview.summary.filters" :key="filter.filter ?? ''">
            <span>{{ filter.filter ?? t("No filter") }}</span>
            <span class="muted mono">{{ t("%lld frames", filter.lights) }}<template v-if="filter.exposure"> · {{ t("%@ total", filter.exposure) }}</template></span>
          </li>
        </ul>
      </section>

      <section :aria-label="t('Checks')">
        <h3>{{ t("Checks") }}</h3>
        <p v-if="overview.checks.length === 0" class="ok">{{ t("All good") }}</p>
        <template v-else>
          <p class="muted">{{ errors > 0 ? t("%lld errors", errors) : "" }}{{ errors > 0 && warnings > 0 ? " · " : "" }}{{ warnings > 0 ? t("%lld warnings", warnings) : "" }}</p>
          <ul class="checks">
            <li v-for="(check, index) in overview.checks" :key="index" :class="check.severity">
              <span class="mark" aria-hidden="true">{{ ICON[check.severity] }}</span>
              <span class="sr">{{ SEVERITY_NAME[check.severity]() }}: </span>{{ check.message }}
            </li>
          </ul>
        </template>
      </section>

      <MosaicSection v-if="stack.mosaic" />

      <section v-if="overview.sessions.length > 0" :aria-label="t('Sessions')">
        <h3>{{ t("Sessions") }}</h3>
        <table class="sessions">
          <thead>
            <tr><th scope="col">{{ t("Session") }}</th><th scope="col">{{ t("Flat") }}</th><th scope="col">{{ t("Dark") }}</th><th scope="col">{{ t("Bias") }}</th></tr>
          </thead>
          <tbody>
            <tr v-for="row in overview.sessions" :key="row.title">
              <th scope="row">{{ row.title }}<span v-for="light in row.lights" :key="light" class="muted line">{{ light }}</span></th>
              <td><span v-for="(cell, index) in row.flats" :key="index" class="cell" :class="{ warns: cell.warns }">{{ cell.text }}</span></td>
              <td><span v-for="(cell, index) in row.darks" :key="index" class="cell" :class="{ warns: cell.warns }">{{ cell.text }}</span></td>
              <td><span v-if="row.bias" class="cell" :class="{ warns: row.bias.warns }">{{ row.bias.text }}</span></td>
            </tr>
          </tbody>
        </table>
      </section>

      <section v-if="overview.masters.length > 0" :aria-label="t('Masters')">
        <h3>{{ t("Masters") }}<span v-if="locked" class="muted note">{{ t("Locked while a stack runs.") }}</span></h3>
        <ul class="masters">
          <li v-for="row in slotRows(overview.masters)" :key="row.key" :class="row.state">
            <div class="line-main">
              <span>{{ row.title }}</span>
              <span class="muted value" :title="row.masterName ?? ''">{{ row.state === "declined" ? t("Declined") : row.masterName ?? "—" }}</span>
              <button v-if="row.state === 'accepted' || row.state === 'declined'" type="button" class="fr-btn-ghost" :disabled="locked" :aria-label="`${t('Reset')}: ${row.title}`" @click="change({ kind: 'resetMaster', slot: row.key })">{{ t("Reset") }}</button>
            </div>
            <p v-if="row.misfit" class="note-line warn">{{ row.misfit }}</p>
            <p v-if="row.state === 'proposed' && row.reasons" class="note-line">{{ row.reasons }}</p>
            <p v-if="row.state === 'noFit' && row.reasons" class="note-line" :title="row.details ?? ''">{{ row.reasons }}</p>
            <div v-if="row.state === 'proposed' && row.masterId" class="actions">
              <button type="button" class="btn primary" :disabled="locked" :aria-label="`${t('Use')}: ${row.title}`" @click="change({ kind: 'acceptMaster', slot: row.key, id: row.masterId! })">{{ t("Use") }}</button>
              <button type="button" class="btn" :disabled="locked" :aria-label="`${t('Decline')}: ${row.title}`" @click="change({ kind: 'declineMaster', slot: row.key })">{{ t("Decline") }}</button>
            </div>
          </li>
        </ul>
      </section>
    </template>
    <ResultsList />
  </div>
</template>

<style scoped>
.overview {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: var(--s-16);
  padding: var(--s-12);
}
section {
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
}
h2,
h3 {
  margin: 0;
  font-size: var(--fs);
  font-weight: var(--fw-strong);
}
h3 {
  color: var(--muted);
  display: flex;
  gap: var(--s-8);
  align-items: baseline;
}
p {
  margin: 0;
}
.muted {
  color: var(--muted);
}
.ok {
  color: var(--ok);
}
.empty {
  align-items: flex-start;
}
.frames {
  display: grid;
  grid-template-columns: max-content max-content;
  gap: var(--s-2) var(--s-16);
  margin: 0;
}
.frames dd {
  margin: 0;
}
.filters,
.checks,
.masters {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.filters li {
  display: flex;
  gap: var(--s-12);
  justify-content: space-between;
  max-width: 28rem;
}
.checks li {
  display: flex;
  gap: var(--s-8);
  align-items: baseline;
}
.checks .mark {
  width: 1.4em;
  text-align: center;
  font-weight: var(--fw-strong);
}
.checks .error .mark {
  color: var(--danger);
}
.checks .warning .mark {
  color: var(--warning);
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.sessions {
  border-collapse: collapse;
  max-width: 100%;
}
.sessions th,
.sessions td {
  text-align: left;
  vertical-align: top;
  padding: var(--s-4) var(--s-12) var(--s-4) 0;
  font-weight: normal;
}
.sessions thead th {
  color: var(--muted);
  border-bottom: var(--hairline) solid var(--line);
}
.line,
.cell {
  display: block;
}
.cell.warns {
  color: var(--warning);
}
.masters li {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
  max-width: 40rem;
}
.line-main {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.value {
  margin-left: auto;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.note-line {
  color: var(--muted);
  font-size: var(--fs-s);
}
.note-line.warn {
  color: var(--warning);
}
.actions {
  display: flex;
  gap: var(--s-8);
}
.note {
  font-size: var(--fs-s);
  font-weight: normal;
}
</style>
