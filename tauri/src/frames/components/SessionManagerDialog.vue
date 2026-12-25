<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { errorText } from "../../api";
import * as api from "../api";
import { askDeleteSession, edit, frames, menuFor } from "../state";
import type { CalibrationPart, Sessions } from "../types";
import FramesDialog from "./FramesDialog.vue";
import FramesMenu, { type MenuEntry } from "./FramesMenu.vue";

// "Manage Sessions" (SIDEREA-109, Swift `SessionManagerSheet`): the sessions of the project in a list, and for the chosen one its name, its
// night, what is in it, which flat, dark and bias calibrate its lights, the sets of calibration frames it uses, and its notes. The name and
// the notes are handed to the project when the field loses the focus, and before the window shows another session or closes.
const emit = defineEmits<{ close: [] }>();
const data = ref<Sessions | null>(null);
const drafts = reactive({ id: "", name: "", notes: "" });
const menu = ref<{ x: number; y: number; entries: MenuEntry[]; label: string } | null>(null);
const creating = ref(false);

async function load(wanted: string | null): Promise<void> {
  try {
    data.value = await api.sessions(wanted);
  } catch (error) {
    frames.message = errorText(error);
    emit("close");
  }
}
onMounted(() => load(frames.sessionsOpen?.selected ?? null));
watch(() => frames.snapshot.revision, () => void load(data.value?.selected ?? null));
watch(
  () => data.value?.detail?.id,
  () => {
    const detail = data.value?.detail;
    drafts.id = detail?.id ?? "";
    drafts.name = detail?.name ?? "";
    drafts.notes = detail?.notes ?? "";
  },
  { immediate: true },
);

const detail = computed(() => data.value?.detail ?? null);
const zones = computed(() => {
  const current = data.value?.timeZone ?? "UTC";
  const intl = Intl as typeof Intl & { supportedValuesOf?: (key: string) => string[] };
  const known = intl.supportedValuesOf ? intl.supportedValuesOf("timeZone") : [];
  return [...new Set([...known, "UTC", current])].sort();
});

/** Hands the typed name and notes over before something else changes. */
async function commit(): Promise<void> {
  const current = detail.value;
  if (!current || drafts.id !== current.id) return;
  if (current.canRename && drafts.name.trim() !== current.name) {
    // A session made by hand cannot go without a name.
    if (drafts.name.trim() !== "" || current.id.startsWith("night")) await edit({ kind: "renameSession", id: current.id, name: drafts.name.trim() });
    else drafts.name = current.name;
  }
  if (drafts.notes !== current.notes) await edit({ kind: "setSessionNotes", id: current.id, text: drafts.notes });
}
async function select(id: string): Promise<void> {
  await commit();
  await load(id);
}
async function close(): Promise<void> {
  await commit();
  emit("close");
}
async function mergeInto(target: string): Promise<void> {
  const current = detail.value;
  if (!current) return;
  await commit();
  await edit({ kind: "mergeSession", id: current.id, into: target });
  await load(target);
}
function mergeMenu(event: MouseEvent): void {
  const targets = detail.value?.mergeTargets ?? [];
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
  const entries: MenuEntry[] = targets.map((target) => ({ kind: "item", label: target.title, run: () => void mergeInto(target.id) }));
  menu.value = { x: box.left, y: box.top - 8 - entries.length * 28, entries, label: t("Merge Into…") };
}
async function remove(): Promise<void> {
  const current = detail.value;
  if (!current) return;
  await commit();
  await askDeleteSession(current.id, current.title);
}
async function setExcluded(use: boolean): Promise<void> {
  if (detail.value) await edit({ kind: "setSessionExcluded", id: detail.value.id, excluded: !use });
}
async function action(index: number): Promise<void> {
  await commit();
  await api.sessionAction(index).then((edited) => (frames.snapshot = edited.snapshot)).catch((error) => (frames.message = errorText(error)));
  await load(data.value?.selected ?? null);
}
function showPart(part: CalibrationPart): void {
  frames.calibrationMark = [[part.session, part.column]];
  void commit().then(() => {
    emit("close");
    frames.calibrationOpen = true;
  });
}
async function setTimeZone(identifier: string): Promise<void> {
  await edit({ kind: "setTimeZone", identifier });
}
async function createSession(event: Event): Promise<void> {
  const field = (event.target as HTMLFormElement).elements.namedItem("name") as HTMLInputElement;
  const name = field.value.trim();
  if (name === "") return;
  creating.value = false;
  const created = await edit({ kind: "newSession", name });
  await load(created);
}
async function setMenu(event: MouseEvent, urls: string[], label: string): Promise<void> {
  const answer = await menuFor(urls);
  if (!answer) return;
  const entries: MenuEntry[] = [];
  if (answer.offersAllSessions) entries.push({ kind: "item", label: t("All Sessions"), checked: answer.allSessionsIsCurrent, run: () => void edit({ kind: "assignSession", urls, scope: "all" }) });
  for (const session of answer.sessions) {
    entries.push({ kind: "item", label: session.title, checked: session.isCurrent && !session.isMixed, mixed: session.isMixed, run: () => void edit({ kind: "chooseSession", urls, session: session.id }) });
  }
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
  menu.value = { x: box.left, y: box.bottom, entries, label };
}
const kindColor = (kind: string): string => (kind === "night" ? "var(--accent)" : kind === "manual" ? "var(--series-2)" : "var(--off)");
</script>

<template>
  <FramesDialog :title="t('Manage Sessions')" width="min(1100px, 96%)" @close="close()">
    <div class="top">
      <p class="fr-muted summary">{{ data?.summary }}</p>
      <label class="zone" :title="t('A night runs from noon to the next noon in this time zone. Changing it moves frames into other nights; names and assignments stay with the dates they were made for.')">
        <span class="fr-muted">{{ t("Time Zone") }}</span>
        <select :value="data?.timeZone" :aria-label="t('Time Zone')" @change="setTimeZone(($event.target as HTMLSelectElement).value)">
          <option v-for="zone in zones" :key="zone" :value="zone">{{ zone }}</option>
        </select>
      </label>
    </div>

    <div v-if="data && data.rows.length === 0" class="empty">
      <h3>{{ t("No sessions yet") }}</h3>
      <p class="fr-muted">{{ t("Sessions are made from the lights. Add lights in the Frames step, or make a session by hand with New Session….") }}</p>
      <button type="button" class="btn" @click="creating = true">{{ t("New Session…") }}</button>
    </div>
    <div v-else-if="data" class="cols">
      <nav class="list" :aria-label="t('Light Sessions')">
        <h3>{{ t("Light Sessions") }}</h3>
        <button
          v-for="row in data.rows"
          :key="row.id"
          type="button"
          class="item"
          :class="{ on: row.id === data.selected, excluded: row.isExcluded }"
          :aria-pressed="row.id === data.selected"
          :aria-label="row.accessibilityLabel"
          @click="select(row.id)"
        >
          <span class="line"><span class="dot" :style="{ background: kindColor(row.kind) }"></span><strong class="name">{{ row.title }}</strong><span class="fr-muted small">{{ row.lightCount }}</span></span>
          <span class="fr-muted small meta">{{ row.meta }}</span>
          <span v-if="row.isExcluded" class="badge">{{ t("Excluded") }}</span>
        </button>
        <button type="button" class="btn new" @click="creating = true">{{ t("New Session…") }}</button>
      </nav>

      <section v-if="detail" :key="detail.id" class="detail">
        <div class="namebar">
          <label class="field">
            <span class="fr-muted">{{ t("Name") }}</span>
            <input v-if="detail.canRename" v-model="drafts.name" class="fr-field" type="text" :placeholder="detail.placeholder" :aria-label="t('Name')" @blur="commit()" @keydown.enter.prevent="commit()" />
            <strong v-else class="fixed">{{ detail.title }}</strong>
          </label>
          <div class="field"><span class="fr-muted">{{ t("Capture date") }}</span><strong class="fixed">{{ detail.night }}</strong></div>
        </div>

        <div class="tiles">
          <div v-for="tile in detail.tiles" :key="tile.id" class="tile" role="group" :aria-label="tile.accessibilityLabel" :title="tile.hint">
            <span class="fr-muted">{{ tile.label }}</span>
            <span class="value"><Icon v-if="tile.warns" name="warn" size="12px" class="warnicon" />{{ tile.value }}</span>
          </div>
        </div>

        <h3 class="label">{{ t("Calibration of the Lights") }}</h3>
        <p v-if="detail.calibration.length === 0" class="fr-muted">{{ detail.calibrationNote }}</p>
        <div v-else class="calib">
          <div v-for="line in detail.calibration" :key="line.filter" class="line">
            <div class="head">
              <div><strong>{{ line.filter }}</strong><div class="fr-muted">{{ line.lights }}</div></div>
              <label v-if="line.withoutFlat" class="check"><input type="checkbox" role="switch" :checked="line.withoutFlat[0]" :disabled="line.withoutFlat[1]" @change="action(line.withoutFlat[2])" />{{ t("Run Without Flat") }}</label>
            </div>
            <div class="parts">
              <div class="part"><h4>{{ t("Flat") }}</h4>
                <button type="button" class="link" :title="t('Show in Sessions and Calibration')" :aria-label="line.flat.accessibilityLabel" @click="showPart(line.flat)"><Icon v-if="line.flat.warns" name="warn" size="12px" class="warnicon" />{{ line.flat.title }} · {{ line.flat.text }}<span class="origin fr-muted" :class="{ missing: line.flat.origin === 'missing' }">{{ line.flat.originText }}</span></button>
              </div>
              <div class="part"><h4>{{ t("Dark") }}</h4>
                <button v-for="part in line.darks" :key="part.column" type="button" class="link" :title="t('Show in Sessions and Calibration')" :aria-label="part.accessibilityLabel" @click="showPart(part)"><Icon v-if="part.warns" name="warn" size="12px" class="warnicon" />{{ part.title }} · {{ part.text }}<span class="origin fr-muted" :class="{ missing: part.origin === 'missing' }">{{ part.originText }}</span></button>
              </div>
              <div class="part"><h4>{{ t("Bias") }}</h4>
                <button v-if="line.bias" type="button" class="link" :title="t('Show in Sessions and Calibration')" :aria-label="line.bias.accessibilityLabel" @click="showPart(line.bias)"><Icon v-if="line.bias.warns" name="warn" size="12px" class="warnicon" />{{ line.bias.title }} · {{ line.bias.text }}<span class="origin fr-muted" :class="{ missing: line.bias.origin === 'missing' }">{{ line.bias.originText }}</span></button>
              </div>
            </div>
          </div>
        </div>

        <h3 class="label">{{ t("Calibration Frames for This Session") }}</h3>
        <p v-if="detail.frameSets.length === 0" class="fr-muted">{{ t("No flats, darks or bias in the project.") }}</p>
        <div v-for="set in detail.frameSets" :key="set.id" class="set" role="group" :aria-label="set.accessibilityLabel">
          <span class="swatch" :style="{ background: `var(--frame-${set.group === 'lights' ? 'light' : set.group === 'darks' ? 'dark' : set.group === 'flats' ? 'flat' : 'bias'})` }"></span>
          <span class="grow">{{ set.title }}</span>
          <span class="fr-muted small">{{ set.scope }}</span>
          <button type="button" class="btn" :disabled="!set.canAssign" :aria-label="t('Sessions for %@', set.title)" @click="setMenu($event, set.urls, set.title)">{{ t("Sessions…") }}</button>
        </div>

        <div class="notes">
          <label class="field grow"><span class="fr-muted">{{ t("Notes") }}</span><textarea v-model="drafts.notes" class="fr-field" rows="3" :aria-label="t('Notes')" @blur="commit()"></textarea></label>
          <label class="check"><input type="checkbox" role="switch" :checked="!detail.isExcluded" @change="setExcluded(($event.target as HTMLInputElement).checked)" />{{ t("Use in Stack") }}</label>
        </div>
      </section>
    </div>

    <footer>
      <template v-if="detail">
        <button type="button" class="btn" :disabled="detail.mergeTargets.length === 0" @click="mergeMenu($event)">{{ t("Merge Into…") }}</button>
        <button type="button" class="btn" :disabled="!detail.canDelete" @click="remove()">{{ t("Delete Session") }}</button>
      </template>
      <span class="grow fr-muted hint">{{ data?.deleteHint }}</span>
      <button type="button" class="btn primary" @click="close()">{{ t("Done") }}</button>
    </footer>

    <FramesDialog v-if="creating" :title="t('New Session')" @close="creating = false">
      <form class="newform" @submit.prevent="createSession">
        <p class="fr-muted">{{ t("The new session is empty. Move lights into it in the Frames table.") }}</p>
        <input name="name" data-initial class="fr-field" type="text" :aria-label="t('Name')" />
        <div class="buttons"><button type="button" class="btn" @click="creating = false">{{ t("Cancel") }}</button><button type="submit" class="btn primary">{{ t("Create") }}</button></div>
      </form>
    </FramesDialog>
    <FramesMenu v-if="menu" :x="menu.x" :y="menu.y" :entries="menu.entries" :label="menu.label" @close="menu = null" />
  </FramesDialog>
</template>

<style scoped>
.top {
  display: flex;
  align-items: center;
  gap: var(--s-12);
}
.summary {
  flex: 1;
  margin: 0;
}
.zone select {
  width: auto;
  max-width: 260px;
}
.zone {
  display: flex;
  align-items: center;
  gap: var(--s-6);
}
.small {
  font-size: var(--fs-s);
}
.empty {
  padding: var(--s-24);
  text-align: center;
}
.cols {
  display: flex;
  gap: var(--s-12);
  min-height: 0;
  height: 60vh;
}
.list {
  width: 280px;
  flex: none;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
}
.list h3,
.label {
  margin: var(--s-4) 0;
  font-size: var(--fs-xs);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.item {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--s-2);
  padding: var(--s-6) var(--s-8);
  border: 0;
  border-radius: var(--r);
  background: transparent;
  color: var(--text);
  text-align: left;
}
.item:hover {
  background: var(--raised-h);
}
.item.on {
  background: var(--accent-soft);
}
.item.excluded {
  opacity: 0.6;
}
.item.excluded .name {
  text-decoration: line-through;
}
.line {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  width: 100%;
}
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}
.meta {
  padding-left: var(--s-16);
}
.badge {
  margin-left: var(--s-16);
  padding: 0 var(--s-6);
  font-size: var(--fs-xs);
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 10%, transparent);
  border-radius: var(--r);
}
.new {
  margin-top: var(--s-8);
  align-self: flex-start;
}
.detail {
  flex: 1;
  min-width: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding-right: var(--s-4);
}
.namebar {
  display: flex;
  gap: var(--s-16);
  align-items: flex-end;
}
.field {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
}
.namebar .field:first-child {
  flex: 1;
}
.fixed {
  height: var(--h-field);
  display: flex;
  align-items: center;
}
.tiles {
  display: flex;
  gap: var(--s-8);
  flex-wrap: wrap;
}
.tile {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  min-width: 110px;
  padding: var(--s-8) var(--s-12);
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-l);
}
.value {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  font-size: var(--fs-l);
}
.warnicon {
  color: var(--accent);
}
.calib {
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-l);
  background: var(--panel);
}
.calib .line {
  display: block;
  padding: var(--s-8) var(--s-12);
  border-top: var(--hairline) solid var(--line);
}
.calib .line:first-child {
  border-top: 0;
}
.head {
  display: flex;
  justify-content: space-between;
  gap: var(--s-12);
}
.parts {
  display: flex;
  gap: var(--s-12);
  margin-top: var(--s-6);
}
.part {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.part h4 {
  margin: 0;
  font-size: var(--fs-s);
  color: var(--muted);
}
.link {
  display: block;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
}
.link :deep(.icon) {
  vertical-align: -2px;
  margin-right: var(--s-4);
}
.origin {
  display: block;
}
.origin.missing {
  color: var(--danger);
}
.set {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  padding: var(--s-6) var(--s-12);
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-l);
}
.swatch {
  width: 10px;
  height: 10px;
  border-radius: 2px; /* carbon-ok: 10px colour swatch, meant to be nearly square */
}
.grow {
  flex: 1;
}
.notes {
  display: flex;
  gap: var(--s-16);
  align-items: flex-start;
}
.notes textarea {
  height: auto;
  padding: var(--s-6) var(--s-8);
  resize: vertical;
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  white-space: nowrap;
}
footer {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.hint {
  text-align: center;
  font-size: var(--fs-s);
}
.newform {
  display: flex;
  flex-direction: column;
  gap: var(--s-12);
}
.newform p {
  margin: 0;
}
.buttons {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
