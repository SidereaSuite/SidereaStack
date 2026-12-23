<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import * as api from "../api";
import { language } from "../i18n";
import { TEXTS } from "../logic/texts";
import { abbreviatePath, recentDate } from "../logic/settings";
import { continueLastProject, forgetRecent, newProjectDialog, openImageFromStart, openProject, openProjectDialog } from "../projectState";
import { openDialog, state } from "../state";
import { WHATS_NEW_TOPIC } from "../logic/help";
import { openHelp } from "../help";
import Icon from "./Icon.vue";

// The start dialog (SIDEREA-250): what to work on. On the left the way into a project (continue the last one, new, open) and the recent
// projects; on the right what is new in this version. Opening an image needs no project.
const version = ref("");
const news = ref<api.WhatsNew | null>(null);
const hasLast = computed(() => state.recents.some((entry) => entry.available));

onMounted(async () => {
  version.value = await getVersion().catch(() => "");
});
// The highlights are written in both languages; they follow the language of the window, also when it changes while the dialog is open.
watch(language, async (current) => {
  news.value = await api.whatsNewRelease(current).catch(() => null);
}, { immediate: true });

function open(entry: api.RecentProjectDto): void {
  if (entry.available) void openProject(entry.path);
}
</script>

<template>
  <main class="start" aria-labelledby="start-title">
    <div class="column main-column">
      <header>
        <h1 id="start-title">{{ TEXTS.start.title }}</h1>
        <span v-if="version" class="badge mono">{{ version }}</span>
      </header>
      <p class="tagline">{{ TEXTS.start.tagline }}</p>
      <div class="actions">
        <button class="btn primary" :disabled="!hasLast || state.loading" @click="continueLastProject()">{{ TEXTS.start.continueLast }}</button>
        <button class="btn" :disabled="state.loading" @click="newProjectDialog()">{{ TEXTS.start.newProject }}</button>
        <button class="btn" :disabled="state.loading" @click="openProjectDialog()">{{ TEXTS.start.openProject }}</button>
        <button class="btn" :disabled="state.loading" @click="openImageFromStart(openDialog)">{{ TEXTS.start.openImage }}</button>
      </div>
      <h2 id="recent-title">{{ TEXTS.start.recent }}</h2>
      <ul v-if="state.recents.length > 0" class="recents" aria-labelledby="recent-title">
        <li v-for="entry in state.recents" :key="entry.path" :class="{ off: !entry.available }">
          <button class="entry" :disabled="!entry.available || state.loading" :title="entry.available ? entry.path : TEXTS.start.unavailable" @click="open(entry)">
            <span class="name">{{ entry.name }}</span>
            <span class="path mono">{{ abbreviatePath(entry.path, state.home) }}</span>
            <span class="date">{{ entry.available ? recentDate(entry.lastOpened) : TEXTS.start.unavailable }}</span>
          </button>
          <button class="forget" :aria-label="TEXTS.start.forget(entry.name)" :title="TEXTS.start.forget(entry.name)" @click="forgetRecent(entry.path)">
            <Icon name="x" />
          </button>
        </li>
      </ul>
      <p v-else class="none">{{ TEXTS.start.noRecent }}</p>
    </div>
    <aside class="column news" aria-labelledby="news-title">
      <h2 id="news-title">{{ news ? TEXTS.start.whatsNew(news.version) : TEXTS.start.whatsNew(version) }}</h2>
      <ul v-if="news && news.entries.length > 0">
        <li v-for="entry in news.entries" :key="entry.title">
          <strong>{{ entry.title }}</strong>
          <span>{{ entry.summary }}</span>
        </li>
      </ul>
      <p v-else class="none">{{ TEXTS.start.noNews }}</p>
      <button type="button" class="btn all-changes" @click="openHelp(WHATS_NEW_TOPIC)">{{ TEXTS.start.seeAll }}</button>
    </aside>
  </main>
</template>

<style scoped>
.start {
  flex: 1;
  min-height: 0;
  display: flex;
  justify-content: center;
  gap: var(--s-32);
  padding: var(--s-32);
  overflow-y: auto;
  background: var(--bg);
}
.column {
  display: flex;
  flex-direction: column;
  gap: var(--s-12);
  min-width: 0;
}
.main-column {
  width: calc(var(--w-dialog) * 1.4);
  max-width: 100%;
}
.news {
  width: var(--w-dialog);
  max-width: 100%;
  padding: var(--s-16);
  background: var(--panel);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-l);
  align-self: flex-start;
}
header {
  display: flex;
  align-items: baseline;
  gap: var(--s-8);
}
h1 {
  margin: 0;
  font-size: var(--fs-xl);
}
h2 {
  margin: var(--s-8) 0 0;
  font-size: var(--fs);
  font-weight: var(--fw-strong);
  color: var(--muted);
}
.badge {
  padding: 0 var(--s-6);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-pill);
  color: var(--muted);
  font-size: var(--fs-s);
}
.tagline,
.none {
  margin: 0;
  color: var(--muted);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-8);
}
.recents {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
.recents li {
  display: flex;
  align-items: stretch;
  border-bottom: var(--hairline) solid var(--line);
}
.recents li:last-child {
  border-bottom: 0;
}
.recents li.off .entry {
  opacity: var(--o-disabled);
}
.entry {
  flex: 1;
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  grid-template-areas: "name date" "path date";
  gap: 0 var(--s-12);
  padding: var(--s-8) var(--s-12);
  text-align: left;
  background: transparent;
  border: 0;
}
.entry:hover:not(:disabled) {
  background: var(--raised-h);
}
.name {
  grid-area: name;
  font-weight: var(--fw-strong);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.path {
  grid-area: path;
  color: var(--muted);
  font-size: var(--fs-s);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.date {
  grid-area: date;
  align-self: center;
  color: var(--muted);
  font-size: var(--fs-s);
}
.forget {
  width: var(--h-row);
  display: flex;
  align-items: center;
  justify-content: center;
  background: transparent;
  border: 0;
  color: var(--muted);
}
.forget:hover {
  color: var(--text);
  background: var(--raised-h);
}
.news ul {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--s-12);
}
.news li {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
}
.news li span {
  color: var(--muted);
  font-size: var(--fs-s);
}
.all-changes {
  align-self: flex-start;
}
</style>
