<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import { state } from "../../state";
import { bytesText } from "../logic/format";
import { change, clearCache, isRunning, stack } from "../state";

// The settings column of the Stack step (Swift `StackingSettingsColumn`): what the pipeline does, and the cache it keeps. Locked while a run
// holds the project (the core refuses the change as well).
const overview = computed(() => stack.overview);
const settings = computed(() => overview.value?.settings);
const locked = computed(() => isRunning() || !!stack.queue?.runningFolder && stack.queue.runningFolder === overview.value?.folder);
const lockedNote = computed(() => (isRunning() ? t("Locked while a stack runs.") : locked.value ? t("Locked while the stack queue stacks this project.") : ""));
const mastersOnly = computed(() => overview.value?.mastersOnly ?? false);
const patterns = ["RGGB", "BGGR", "GRBG", "GBRG"];

function sigma(kind: "lowSigma" | "highSigma", event: Event): void {
  const value = Number.parseFloat((event.target as HTMLInputElement).value);
  if (Number.isFinite(value)) void change({ kind, value });
  else void change({ kind, value: settings.value?.[kind] ?? 3 });
}
function bayer(event: Event): void {
  const value = (event.target as HTMLSelectElement).value;
  void change({ kind: "bayer", value: value === "" ? null : value });
}
function reference(event: Event): void {
  const value = (event.target as HTMLSelectElement).value;
  void change({ kind: "reference", path: value === "" ? null : value });
}
const checked = (event: Event): boolean => (event.target as HTMLInputElement).checked;
</script>

<template>
  <aside v-if="overview && settings" class="settings" :aria-label="t('Settings')">
    <header class="head">
      <h2>{{ t("Settings") }}</h2>
      <span class="muted note">{{ lockedNote }}</span>
    </header>
    <div class="body">
      <p v-if="mastersOnly" class="muted hint">{{ t("Without lights only the master options apply.") }}</p>
      <template v-else>
        <label class="row">
          <span>{{ t("Bayer pattern") }}</span>
          <select :value="settings.bayerOverride ?? ''" :disabled="locked" @change="bayer">
            <option value="">{{ overview.summary.format?.pattern ? t("From header (%@)", overview.summary.format.pattern) : t("From header") }}</option>
            <option v-for="pattern in patterns" :key="pattern" :value="pattern">{{ pattern }}</option>
          </select>
        </label>
        <label class="row">
          <span>{{ t("Reference frame") }}</span>
          <select :value="settings.reference ?? ''" :disabled="locked" @change="reference">
            <option value="">{{ t("Automatic") }}</option>
            <option v-for="light in overview.lights" :key="light.path" :value="light.path">{{ light.name }}</option>
          </select>
        </label>
        <h3>{{ t("Integration") }}</h3>
        <label class="row">
          <span>{{ t("Low rejection σ") }}</span>
          <input class="num" type="number" min="0.5" max="10" step="0.1" :value="settings.lowSigma" :disabled="locked" @change="sigma('lowSigma', $event)" />
        </label>
        <label class="row">
          <span>{{ t("High rejection σ") }}</span>
          <input class="num" type="number" min="0.5" max="10" step="0.1" :value="settings.highSigma" :disabled="locked" @change="sigma('highSigma', $event)" />
        </label>
        <label class="check"><input type="checkbox" :checked="settings.normalizes" :disabled="locked" @change="change({ kind: 'normalizes', value: checked($event) })" />{{ t("Normalize frames") }}</label>
        <label class="check" :title="settings.mosaic ? t('A mosaic has no rejection map.') : ''">
          <input type="checkbox" :checked="settings.mosaic ? false : settings.makesRejectionMap" :disabled="locked || settings.mosaic" @change="change({ kind: 'rejectionMap', value: checked($event) })" />{{ t("Rejection map") }}
        </label>
        <h3>{{ t("Calibration") }}</h3>
        <label class="check"><input type="checkbox" :checked="settings.correctsCosmetics" :disabled="locked" @change="change({ kind: 'cosmetics', value: checked($event) })" />{{ t("Hot/cold pixel correction") }}</label>
      </template>
      <div class="group">
        <div v-if="overview.builtMasters.length > 0" class="names">
          <h3>{{ t("Master Names") }}</h3>
          <label v-for="master in overview.builtMasters" :key="master.key" class="name">
            <span class="muted">{{ master.title }}</span>
            <input v-model="stack.typedNames[master.key]" class="text" type="text" :placeholder="master.placeholder ?? t('Name of the master frames')" :disabled="locked" />
          </label>
          <p class="muted hint">{{ t("The kind is added to each name, like “2026-04-20 – Dark 180 s”; a master made for one session also gets that session, like “2026-04-20 – Flat CL · 20 Apr 2026”. An empty field uses the day the frames of that master were captured. The same name replaces earlier masters, another name keeps them.") }}</p>
        </div>
        <label class="check"><input type="checkbox" :checked="settings.addsMastersToLibrary" :disabled="locked" @change="change({ kind: 'addsMasters', value: checked($event) })" />{{ t("Add new masters to the library") }}</label>
        <p class="muted hint">{{ t("Built masters are saved in the masters folder of the project.") }}</p>
        <label v-if="state.viewerAvailable" class="check"><input type="checkbox" :checked="settings.mirrorsResults" :disabled="locked" @change="change({ kind: 'mirrorsResults', value: checked($event) })" />{{ t("Mirror results to iCloud Drive") }}</label>
        <p v-if="state.viewerAvailable" class="muted hint">{{ t("Copies finished stacks, a preview and the frame report to iCloud Drive for Siderea Viewer on iPhone and iPad.") }}</p>
      </div>
      <h3>{{ t("Cache") }}</h3>
      <div class="meta"><span class="muted">{{ t("Stacking steps") }}</span><span class="mono">{{ bytesText(overview.cache.stacking) }}</span></div>
      <div class="meta"><span class="muted">{{ t("Undo history") }}</span><span class="mono">{{ bytesText(overview.cache.history) }}</span></div>
      <button type="button" class="btn" :disabled="locked || overview.cache.stacking === 0" @click="clearCache()">{{ t("Clear Cache") }}</button>
      <p class="muted hint">{{ t("Stacking steps are kept so the next run can skip what has not changed. The undo history of the open image stays.") }}</p>
      <label class="check"><input type="checkbox" :checked="settings.savesDiskSpace" :disabled="locked" @change="change({ kind: 'savesDiskSpace', value: checked($event) })" />{{ t("Save disk space") }}</label>
      <p class="muted hint">{{ t("Deletes the frames of a step as soon as the next one has made its own, so calibration, debayer and alignment never fill the disk together (about a third of the space). The result is identical. A changed setting of those steps starts over from your frames; a changed integration does not.") }}</p>
    </div>
  </aside>
</template>

<style scoped>
.settings {
  width: 350px;
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border-left: var(--hairline) solid var(--line);
}
.head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--s-8);
  padding: var(--s-8) var(--s-12);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
}
.head h2,
h3 {
  margin: 0;
  font-size: var(--fs);
  font-weight: var(--fw-strong);
}
h3 {
  color: var(--muted);
  padding-top: var(--s-8);
  border-top: var(--hairline) solid var(--line);
}
.body {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding: var(--s-12);
  overflow: auto;
}
.group {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-8);
}
.row select,
.num {
  width: 140px;
}
.num {
  text-align: right;
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.name {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.text {
  width: 100%;
}
.meta {
  display: flex;
  justify-content: space-between;
}
.muted {
  color: var(--muted);
}
.hint {
  margin: 0;
  font-size: var(--fs-s);
  line-height: var(--lh-text);
}
.note {
  font-size: var(--fs-s);
}
select,
input[type="number"],
input[type="text"] {
  height: var(--h-field);
  padding: 0 var(--s-8);
  background: var(--field);
  color: var(--text);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
}
</style>
