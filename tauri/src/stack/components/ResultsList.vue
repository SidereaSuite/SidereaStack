<script setup lang="ts">
import { ref } from "vue";
import { t } from "../../i18n";
import FramesDialog from "../../frames/components/FramesDialog.vue";
import { bytesText } from "../logic/format";
import { deleteResult, isRunning, openComparison, openResult, stack } from "../state";
import type { ResultDto } from "../types";

// The results of the project (Swift `ResultsSection`): each finished stack, newest first, with its variant. Opening goes to a window of the
// canvas; a result that has variants of its run opens with them too. Deleting asks first, and Return never confirms it.
const pending = ref<ResultDto | null>(null);
const when = (seconds: number): string => new Date(seconds * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

async function remove(): Promise<void> {
  const file = pending.value;
  pending.value = null;
  if (file) await deleteResult(file.path);
}
</script>

<template>
  <section class="results" :aria-label="t('Results')">
    <h3>{{ t("Results") }}<span class="count muted">{{ stack.results.length }}</span></h3>
    <p v-if="stack.results.length === 0" class="muted">{{ t("A finished stack is saved here as a FITS file.") }}</p>
    <ul v-else>
      <li v-for="file in stack.results" :key="file.path">
        <button type="button" class="open" :title="file.path" @click="openResult(file.path)">
          <span class="name">{{ file.name }}</span>
          <span class="muted mono">{{ when(file.modified) }} · {{ bytesText(file.size) }}</span>
        </button>
        <span v-if="file.variant" class="variant" :aria-label="t('Variant %@', file.variant)">{{ file.variant }}</span>
        <button v-if="file.hasComparison" type="button" class="btn" @click="openComparison(file.path)">{{ t("Open with Its Variants") }}</button>
        <button type="button" class="fr-btn-ghost" :disabled="isRunning()" :aria-label="`${t('Delete Result')}: ${file.name}`" @click="pending = file">{{ t("Delete Result") }}</button>
      </li>
    </ul>
    <FramesDialog v-if="pending" :title="t('Delete “%@”?', pending.name)" alert @close="pending = null">
      <p class="muted">{{ t("The file is removed from the disk.") }}</p>
      <footer>
        <button type="button" class="btn primary" @click="pending = null">{{ t("Cancel") }}</button>
        <button type="button" class="btn danger" @click="remove()">{{ t("Delete Result") }}</button>
      </footer>
    </FramesDialog>
  </section>
</template>

<style scoped>
.results {
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
}
h3 {
  margin: 0;
  display: flex;
  gap: var(--s-8);
  font-size: var(--fs);
  font-weight: var(--fw-strong);
  color: var(--muted);
}
p {
  margin: 0;
}
ul {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
li {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.open {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  text-align: left;
  background: transparent;
  border: 0;
  color: var(--text);
  padding: var(--s-2) var(--s-4);
  border-radius: var(--r);
}
.open:hover {
  background: var(--raised-h);
}
.muted {
  color: var(--muted);
}
.variant {
  padding: 0 var(--s-6);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  font-size: var(--fs-s);
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
