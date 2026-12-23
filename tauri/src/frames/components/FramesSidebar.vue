<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import * as api from "../api";
import { groupChosen, sessionChosen } from "../logic/request";
import { askDeleteSession, chooseAll, chooseGroup, chooseSession, edit, frames } from "../state";
import type { GroupId } from "../types";
import type { MenuEntry } from "./FramesMenu.vue";

// The sidebar of the step (Swift `FramesSidebar`): the sessions, the groups, and the project's masters. A click filters the table, Command or
// Control click adds to the filter. The context menu of a session renames, merges, excludes and deletes it.
const emit = defineEmits<{ menu: [x: number, y: number, entries: MenuEntry[], label: string]; calibration: []; manage: [] }>();

const sidebar = computed(() => frames.snapshot.sidebar);
const GROUP_ICON: Record<GroupId, string> = { lights: "frame-light", darks: "frame-dark", flats: "frame-flat", bias: "frame-bias", unsorted: "star" };
const tint = (group: GroupId): string | undefined => (group === "unsorted" ? undefined : `var(--frame-${group === "lights" ? "light" : group === "darks" ? "dark" : group === "flats" ? "flat" : "bias"})`);
const onFrames = computed(() => frames.page === "frames");
const additive = (event: MouseEvent): boolean => event.metaKey || event.ctrlKey;

async function sessionMenu(event: MouseEvent, key: string, id: string | null): Promise<void> {
  event.preventDefault();
  if (id === null) return;
  const menu = await api.sessionMenu(key).catch(() => null);
  if (!menu) return;
  const entries: MenuEntry[] = [
    { kind: "item", label: t("Rename…"), disabled: !menu.canRename, run: () => (frames.renameSession = { id: menu.id, name: menu.name, placeholder: menu.title, canBeEmpty: menu.id.startsWith("night") }) },
    { kind: "heading", label: t("Merge Into") },
    ...menu.mergeTargets.map<MenuEntry>((target) => ({ kind: "item", label: target.title, run: () => void edit({ kind: "mergeSession", id: menu.id, into: target.id }) })),
    { kind: "separator" },
    { kind: "item", label: menu.isExcluded ? t("Include in Stack") : t("Exclude from Stack"), run: () => void edit({ kind: "setSessionExcluded", id: menu.id, excluded: !menu.isExcluded }) },
  ];
  if (menu.canDelete) entries.push({ kind: "separator" }, { kind: "item", label: t("Delete Session"), danger: true, run: () => void askDeleteSession(menu.id, menu.title) });
  entries.push({ kind: "separator" }, { kind: "item", label: t("Manage Sessions…"), run: () => (frames.sessionsOpen = { selected: menu.id }) });
  emit("menu", event.clientX, event.clientY, entries, menu.title);
}
</script>


<template>
  <nav class="side" :aria-label="t('Frames')">
    <h3 class="header">{{ t("Sessions") }}</h3>
    <p v-if="sidebar.sessions.length <= 1" class="fr-muted hint">{{ t("No sessions yet.") }}</p>
    <button
      v-for="session in sidebar.sessions"
      :key="session.key"
      type="button"
      class="row"
      :class="{ on: onFrames && sessionChosen(frames.request.filter, session.key), excluded: session.isExcluded }"
      :aria-pressed="onFrames && sessionChosen(frames.request.filter, session.key)"
      :aria-label="session.isExcluded ? `${session.title}, ${t('Excluded')}` : session.title"
      @click="session.id === null ? chooseAll() : chooseSession(session.key, additive($event))"
      @contextmenu="sessionMenu($event, session.key, session.id)"
    >
      <Icon :name="session.id === null ? 'calendar-all' : 'calendar'" />
      <span class="title">{{ session.title }}</span>
      <span class="count">{{ session.count }}</span>
    </button>

    <h3 class="header">{{ t("Groups") }}</h3>
    <button
      v-for="group in sidebar.groups"
      :key="group.group"
      type="button"
      class="row group"
      :class="{ on: onFrames && groupChosen(frames.request.filter, group.group) }"
      :style="tint(group.group) ? { '--tint': tint(group.group) } : undefined"
      :aria-pressed="onFrames && groupChosen(frames.request.filter, group.group)"
      @click="chooseGroup(group.group, additive($event))"
    >
      <Icon :name="GROUP_ICON[group.group]" :style="tint(group.group) ? { color: tint(group.group) } : undefined" />
      <span class="title">{{ group.name }}</span>
      <span class="count">{{ group.count }}</span>
    </button>

    <div class="buttons">
      <button type="button" class="btn" :disabled="!frames.snapshot.hasLights" @click="emit('manage')">
        <Icon name="sliders" />{{ t("Manage Sessions…") }}
      </button>
      <button
        type="button"
        class="btn"
        :disabled="!frames.snapshot.hasLights"
        :title="frames.snapshot.hasLights ? undefined : t('Sessions and Calibration compares your light frames with their flats, darks and bias. Add light frames in the Frames step first.')"
        @click="emit('calibration')"
      >
        <Icon name="calib" />{{ t("Sessions and Calibration…") }}
      </button>
    </div>

    <h3 class="header">{{ t("Project") }}</h3>
    <button type="button" class="row" :class="{ on: frames.page === 'projectMasters' }" :aria-pressed="frames.page === 'projectMasters'" @click="frames.page = 'projectMasters'">
      <Icon name="layers" /><span class="title">{{ t("Project Masters") }}</span>
    </button>
    <button type="button" class="row" :class="{ on: frames.page === 'masterLibrary' }" :aria-pressed="frames.page === 'masterLibrary'" @click="frames.page = 'masterLibrary'">
      <Icon name="layers" /><span class="title">{{ t("Master Library") }}</span>
    </button>
  </nav>
</template>

<style scoped>
.side {
  width: 220px;
  flex: none;
  min-height: 0;
  overflow-y: auto;
  padding-bottom: var(--s-12);
  background: var(--chrome);
  border-right: var(--hairline) solid var(--line);
}
.header {
  margin: 0;
  padding: var(--s-12) var(--s-12) var(--s-4);
  font-size: var(--fs-xs);
  font-weight: var(--fw-strong);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.hint {
  margin: 0;
  padding: var(--s-4) var(--s-12);
  font-size: var(--fs-s);
}
.row {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--s-8);
  width: 100%;
  height: var(--h-row);
  padding: 0 var(--s-12);
  border: 0;
  border-radius: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
}
.row.group {
  background: color-mix(in srgb, var(--tint, transparent) 4%, transparent);
}
.row:hover {
  background: var(--raised-h);
}
.row.on {
  background: var(--accent-soft);
}
.row.on::before {
  content: "";
  position: absolute;
  inset: 0 auto 0 0;
  width: 3px;
  background: var(--accent);
}
.row.group.on::before {
  background: color-mix(in srgb, var(--tint, var(--accent)) 55%, transparent);
}
.row.excluded .title {
  opacity: 0.55;
  text-decoration: line-through;
}
.title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.count {
  color: var(--muted);
  font-size: var(--fs-s);
}
.buttons {
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
  padding: var(--s-12);
}
.buttons .btn {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: var(--s-6);
  height: auto;
  min-height: var(--h-btn);
  padding-block: var(--s-4);
  text-align: left;
  white-space: normal;
}
</style>
