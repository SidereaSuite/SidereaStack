<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../i18n";
import * as api from "../api";
import { frameHeader } from "../frames/api";
import { state } from "../state";

// The complete header of a FITS or XISF file (SIDEREA-143): every card in file order with keyword, value and comment, read again from the
// file by `stack_io::FileHeader` (the image only keeps what Siderea understands). Search narrows the lines; Copy puts the shown cards on
// the clipboard, one per line, tab separated. Esc clears the search, and closes the window once it is empty.
const header = ref<api.FileHeaderDto | null>(null);
const failure = ref<string | null>(null);
const search = ref("");
const field = ref<HTMLInputElement | null>(null);

const shown = computed(() => {
  const needle = search.value.trim().toLowerCase();
  const cards = header.value?.cards ?? [];
  return needle === "" ? cards : cards.filter((card) => [card.keyword, card.value, card.comment].some((text) => text.toLowerCase().includes(needle)));
});

async function load(): Promise<void> {
  header.value = null;
  failure.value = null;
  search.value = "";
  try {
    header.value = state.headerPath ? await frameHeader(state.headerPath) : await api.fileHeader();
  } catch (error) {
    failure.value = api.errorText(error);
  }
}

async function copy(): Promise<void> {
  const text = shown.value.map((card) => `${card.keyword}\t${card.value}\t${card.comment}`).join("\n");
  await navigator.clipboard.writeText(text);
  state.notice = t("Copied %lld header cards", shown.value.length);
}

function close(): void {
  state.headerOpen = false;
  state.headerPath = null;
}

function onKey(event: KeyboardEvent): void {
  if (!state.headerOpen) return;
  if (event.key === "Escape") {
    if (search.value === "") close();
    else search.value = "";
  } else if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "f") {
    event.preventDefault();
    field.value?.focus();
  }
}

watch(() => state.headerOpen, (open) => open && void load(), { immediate: true });
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div v-if="state.headerOpen" class="scrim" @click.self="close()">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="header-title">
      <header>
        <div>
          <h2 id="header-title">{{ t("File Header") }}</h2>
          <span class="sub">{{ header ? t("%@, %@, %lld cards", header.name, header.format, header.cards.length) : state.doc?.name }}</span>
        </div>
        <button class="btn" :aria-label="t('Close')" @click="close()">×</button>
      </header>
      <div class="search">
        <input ref="field" v-model="search" class="input" type="search" :placeholder="t('Search keyword, value or comment')" :aria-label="t('Search the header')" />
        <button class="btn" :disabled="shown.length === 0" @click="copy()">{{ t("Copy") }}</button>
      </div>
      <p v-if="failure" class="message danger" role="alert">{{ failure }}</p>
      <p v-else-if="!header" class="message">{{ t("Reading the header…") }}</p>
      <p v-else-if="shown.length === 0" class="message">{{ t("No card matches “%@”.", search) }}</p>
      <div v-else class="table" role="table" :aria-label="t('Header Cards')">
        <div v-for="(card, index) in shown" :key="index" class="card" role="row">
          <span class="keyword mono" role="cell">{{ card.keyword }}</span>
          <span class="value mono" role="cell">{{ card.value }}</span>
          <span class="comment" role="cell">{{ card.comment }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.scrim {
  position: fixed;
  inset: 0;
  z-index: 10;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--scrim);
}
.dialog {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  width: min(860px, 92%);
  height: min(600px, 86%);
  padding: var(--s-12);
  background: var(--bg);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
}
header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
}
h2 {
  margin: 0;
  font-size: var(--fs-l);
}
.sub {
  color: var(--muted);
  font-size: var(--fs-s);
}
.search {
  display: flex;
  gap: var(--s-8);
}
.input {
  flex: 1;
  height: var(--h-field);
  padding: 0 var(--s-8);
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  user-select: text;
}
.table {
  flex: 1;
  min-height: 0;
  overflow: auto;
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  user-select: text;
}
.card {
  display: grid;
  grid-template-columns: minmax(80px, 110px) minmax(120px, 340px) 1fr;
  gap: var(--s-12);
  padding: var(--s-2) var(--s-8);
  font-size: var(--fs-s);
}
.card:nth-child(even) {
  background: var(--raised);
}
.keyword {
  font-weight: var(--fw-strong);
}
.value,
.comment {
  overflow-wrap: anywhere;
}
.comment {
  color: var(--muted);
}
.message {
  margin: var(--s-24);
  color: var(--muted);
  text-align: center;
}
.danger {
  color: var(--danger);
}
</style>
