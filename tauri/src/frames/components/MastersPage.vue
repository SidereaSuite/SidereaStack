<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import * as api from "../api";
import { errorText } from "../../api";
import { state as app } from "../../state";
import { askDeleteLibrary, changeLibraryFolder } from "../library";
import { frames, loadMasters } from "../state";
import type { Library, MasterRow, MastersList } from "../types";

// The project's masters and the master library as pages of the Frames step (SIDEREA-219, 221, 222, 223, 224): the masters by kind with their
// values, a tag on the ones the project uses, rename in place, validity, and a delete that asks first and says what goes. What a row says is
// `MasterListing` in the package; a file is only ever deleted through the library's own rules, so nothing else in the folder can be touched.
const props = defineProps<{ kind: "library" | "project" }>();

const isLibrary = computed(() => props.kind === "library");
const list = computed<MastersList | null>(() => (isLibrary.value ? (frames.library?.masters ?? null) : frames.projectMasters));
const selected = ref<string | null>(null);
const renaming = ref<{ id: string; draft: string } | null>(null);
const renameField = ref<HTMLInputElement[] | HTMLInputElement | null>(null);

onMounted(() => void loadMasters());
watch(() => [frames.snapshot.revision, props.kind], () => void loadMasters());

const tint = (kind: string): string => `var(--frame-${kind === "bias" ? "bias" : kind})`;
const ICONS: Record<string, string> = { bias: "frame-bias", dark: "frame-dark", flat: "frame-flat" };

function fail(error: unknown): void {
  frames.message = errorText(error);
}

async function beginRename(row: MasterRow): Promise<void> {
  if (!isLibrary.value) return;
  selected.value = row.id;
  renaming.value = { id: row.id, draft: row.name };
  await nextTick();
  const field = Array.isArray(renameField.value) ? renameField.value[0] : renameField.value;
  field?.focus();
  field?.select();
}

async function commitRename(row: MasterRow): Promise<void> {
  const current = renaming.value;
  renaming.value = null;
  const name = current?.draft.trim() ?? "";
  // An empty name keeps the old one.
  if (!current || name === "" || name === row.name) return;
  try {
    await api.renameMaster(row.id, name);
  } catch (error) {
    fail(error);
  }
  await loadMasters();
}

function openValidity(row: MasterRow): void {
  frames.validity = { id: row.id, project: !isLibrary.value, name: row.name, from: row.validityFrom, until: row.validityUntil };
}

function askDelete(row: MasterRow): void {
  const permanent = isLibrary.value ? t("The master is removed from the library and cannot be restored.") : t("The file is removed from the disk.");
  const used = row.isUsedByProject ? t("This project uses it as its %@ master. After deleting it, the project builds that master from its frames again.", row.kindName) + "\n\n" : "";
  frames.confirm = {
    title: t("Delete “%@”?", row.name),
    message: used + permanent,
    button: t("Delete Master"),
    run: async () => {
      try {
        frames.snapshot = await api.removeMaster(row.id, !isLibrary.value);
        if (selected.value === row.id) selected.value = null;
      } catch (error) {
        fail(error);
      }
      await loadMasters();
    },
  };
}

async function toLibrary(row: MasterRow, moving: boolean): Promise<void> {
  try {
    frames.snapshot = await api.masterToLibrary(row.id, moving);
  } catch (error) {
    fail(error);
  }
  await loadMasters();
}

async function importMasters(): Promise<void> {
  const chosen = await open({ title: t("Import Master Frames…"), multiple: true, directory: false, filters: [{ name: "FITS", extensions: ["fits", "fit", "fts"] }] });
  const paths = Array.isArray(chosen) ? chosen : typeof chosen === "string" ? [chosen] : [];
  if (paths.length === 0) return;
  try {
    const rejected = await api.importMasters(paths);
    if (rejected.length > 0) frames.message = rejected.join("\n");
  } catch (error) {
    fail(error);
  }
  await loadMasters();
}

// MARK: The library's folder

async function chooseFolder(): Promise<void> {
  const library = frames.library;
  if (!library) return;
  const chosen = await open({ title: t("Choose the folder for the master library"), directory: true, multiple: false });
  if (typeof chosen === "string") await moveLibrary(library, chosen);
}

async function moveLibrary(library: Library, folder: string | null): Promise<void> {
  try {
    await changeLibraryFolder(library, folder);
  } catch (error) {
    fail(error);
  }
  await loadMasters();
}

function deleteLibrary(): void {
  const library = frames.library;
  if (!library) return;
  askDeleteLibrary(library, async (error) => {
    if (error) fail(error);
    await loadMasters();
    frames.snapshot = await api.snapshot();
  });
}

const title = computed(() => (isLibrary.value ? t("Master Library") : t("Project Masters")));
</script>

<template>
  <section class="masters" :aria-label="title">
    <header class="top">
      <h2>{{ title }}</h2>
      <span class="fr-muted count">{{ list?.count ?? 0 }}</span>
    </header>

    <div v-if="isLibrary && frames.library" class="folder">
      <span class="fr-muted">{{ t("Choose the folder for the master library") }}</span>
      <span class="path mono" :title="frames.library.folder">{{ frames.library.folder }}</span>
      <button type="button" class="btn" @click="chooseFolder()">{{ t("Choose…") }}</button>
      <button v-if="!frames.library.isDefault" type="button" class="btn" @click="frames.library && moveLibrary(frames.library, null)">{{ t("Reset") }}</button>
      <button type="button" class="btn danger" :disabled="!frames.library.holdsLibrary && frames.library.masters.count === 0" @click="deleteLibrary()">{{ t("Delete Library…") }}</button>
    </div>
    <p v-if="isLibrary && frames.library?.folderIsMissing" class="warn" role="alert">{{ t("The master library folder is not available. Connect the drive it is on, or choose another folder in the Settings.") }}</p>

    <div v-if="!list || list.count === 0" class="empty">
      <template v-if="isLibrary">
        <p class="fr-title">{{ t("No masters") }}</p>
        <p class="fr-muted">{{ t("Add finished bias, dark and flat frames with File → Import Master Frames…, or tick “Add new masters to the library” in the Stack step to keep the ones a stack builds.") }}</p>
        <button type="button" class="btn" @click="importMasters()">{{ t("Import Master Frames…") }}</button>
      </template>
      <p v-else class="fr-muted">{{ t("Masters built by a stack are saved here.") }}</p>
    </div>

    <template v-else>
      <div v-for="section in list.sections" :key="section.kind" class="section">
        <h3 class="sechead" :style="{ color: tint(section.kind) }">
          <Icon :name="ICONS[section.kind] ?? 'star'" />
          <span>{{ section.title }}</span>
          <span class="fr-muted">{{ section.rows.length }}</span>
        </h3>
        <div
          v-for="row in section.rows"
          :key="row.id"
          class="row"
          :class="{ on: selected === row.id }"
          tabindex="0"
          role="row"
          :aria-selected="selected === row.id"
          :aria-label="[row.name, row.kindName, row.values, row.details, row.validityText, row.isUsedByProject ? t('Used by this project') : ''].filter(Boolean).join(', ')"
          @click="selected = row.id"
          @dblclick="beginRename(row)"
          @keydown.enter.self.prevent="beginRename(row)"
          @keydown.space.self.prevent="selected = row.id"
          @keydown.delete.self.prevent="askDelete(row)"
          @keydown.backspace.self.prevent="askDelete(row)"
        >
          <div class="lines">
            <div class="name">
              <input
                v-if="renaming?.id === row.id"
                ref="renameField"
                v-model="renaming.draft"
                class="fr-field rename"
                :aria-label="t('Name')"
                @keydown.enter.prevent="commitRename(row)"
                @keydown.escape.stop.prevent="renaming = null"
                @blur="renaming && commitRename(row)"
              />
              <template v-else>
                <span class="title" :title="row.name">{{ row.name }}</span>
                <span class="grow"></span>
                <span class="badge" :style="{ '--tint': tint(row.kind) }">{{ row.kindName }}</span>
                <span v-if="!isLibrary && row.inLibrary" class="tag">{{ t("In Library") }}</span>
                <span v-if="row.isUsedByProject" class="tag use"><Icon name="check" size="9px" />{{ t("In use") }}</span>
              </template>
            </div>
            <div v-if="row.values" class="fr-muted small" :title="row.values">{{ row.values }}</div>
            <div class="fr-muted small" :title="row.details">{{ row.details }}</div>
            <button type="button" class="validity small" :class="{ limited: !row.validityIsUnlimited }" :title="t('Change the nights this master is valid for')" @click.stop="openValidity(row)">{{ row.validityText }}</button>
          </div>
          <div class="actions">
            <button v-if="isLibrary" type="button" class="fr-btn-ghost" @click.stop="beginRename(row)">{{ t("Rename") }}</button>
            <button type="button" class="fr-btn-ghost" @click.stop="openValidity(row)">{{ t("Validity…") }}</button>
            <template v-if="!isLibrary">
              <button type="button" class="fr-btn-ghost" @click.stop="toLibrary(row, true)">{{ t("Move to Master Library") }}</button>
              <button type="button" class="fr-btn-ghost" :disabled="row.inLibrary" :title="row.inLibrary ? t('This master is in the library already') : ''" @click.stop="toLibrary(row, false)">{{ t("Add to Master Library") }}</button>
            </template>
            <button type="button" class="fr-btn-ghost" :aria-label="t('Delete')" :title="t('Delete')" @click.stop="askDelete(row)"><Icon name="x" /></button>
          </div>
        </div>
      </div>
      <footer v-if="isLibrary" class="foot">
        <p class="fr-muted">{{ t("Suggestions are accepted or declined in the Stack step.") }}</p>
        <div class="buttons">
          <button type="button" class="btn" @click="importMasters()">{{ t("Import…") }}</button>
          <button type="button" class="fr-btn-ghost" @click="app.step = 'stack'">{{ t("Go to Stack") }}</button>
        </div>
      </footer>
    </template>
  </section>
</template>

<style scoped>
.masters {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  overflow: auto;
  background: var(--panel);
}
.top {
  display: flex;
  align-items: baseline;
  gap: var(--s-8);
  padding: var(--s-12) var(--s-16) var(--s-8);
}
h2 {
  margin: 0;
  font-size: var(--fs-l);
}
.folder {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  padding: var(--s-8) var(--s-16);
  border-bottom: var(--hairline) solid var(--line);
}
.path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.btn.danger {
  border-color: var(--danger);
  color: var(--danger);
}
.warn {
  margin: 0;
  padding: var(--s-12) var(--s-16);
  color: var(--warning);
  border-bottom: var(--hairline) solid var(--line);
}
.empty {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--s-8);
  padding: var(--s-16);
}
.empty p {
  margin: 0;
}
.sechead {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  margin: 0;
  padding: var(--s-12) var(--s-16) var(--s-4);
  font-size: var(--fs);
}
.row {
  display: flex;
  align-items: flex-start;
  gap: var(--s-12);
  padding: var(--s-6) var(--s-16) var(--s-6) var(--s-24);
  border-bottom: var(--hairline) solid var(--line);
  position: relative;
}
.row.on {
  background: var(--accent-soft);
}
.row.on::before {
  content: "";
  position: absolute;
  inset: 0 auto 0 0;
  width: var(--s-2);
  background: var(--accent);
}
.lines {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
}
.name {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  min-height: var(--h-field);
}
.title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.grow {
  flex: 1;
}
.rename {
  flex: 1;
}
.small {
  font-size: var(--fs-s);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.validity {
  border: 0;
  background: transparent;
  padding: 0;
  text-align: left;
  color: var(--muted);
}
.validity.limited {
  color: var(--text);
}
.badge,
.tag {
  display: inline-flex;
  align-items: center;
  gap: var(--s-4);
  height: 18px;
  padding: 0 var(--s-6);
  font-size: var(--fs-xs);
  border-radius: var(--r-pill);
  white-space: nowrap;
}
.badge {
  border: var(--hairline) solid color-mix(in srgb, var(--tint) 55%, transparent);
  background: color-mix(in srgb, var(--tint) 18%, transparent);
}
.tag {
  border: var(--hairline) solid var(--line-strong);
  color: var(--muted);
}
.tag.use {
  border-color: transparent;
  background: var(--accent-soft);
  color: var(--accent-ink);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--s-2);
  opacity: 0.85;
}
.foot {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding: var(--s-12) var(--s-16);
}
.foot p {
  margin: 0;
}
.buttons {
  display: flex;
  gap: var(--s-4);
}
</style>
