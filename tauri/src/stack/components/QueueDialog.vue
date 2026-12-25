<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import FramesDialog from "../../frames/components/FramesDialog.vue";
import { reveal } from "../../frames/api";
import * as api from "../api";
import { addFoldersToQueue, addOpenProjectToQueue, queueCommand, stack } from "../state";
import { barWidth } from "../logic/format";
import type { QueueEntry } from "../types";

// The stack queue (Swift `StackQueueWindow`): project folders stacked one after another while the person keeps working. A row says whether
// it waits, runs (with its step), finished (with its results), failed or was cancelled. The queue's own rules (waiting while the main window
// stacks, one project at a time) live in Rust.
const queue = computed(() => stack.queue);
const close = (): void => {
  stack.dialog = null;
};

function status(entry: QueueEntry): string {
  switch (entry.status) {
    case "waiting": return t("Waiting");
    case "running": return t("Running · %lld %%", Math.round((entry.fraction ?? 0) * 100));
    case "finished": return entry.resultPaths.length === 1 ? t("Finished · 1 result") : t("Finished · %lld results", entry.resultPaths.length);
    case "failed": return t("Failed");
    default: return t("Cancelled");
  }
}
const canRemove = (entry: QueueEntry): boolean => entry.status !== "running";
</script>

<template>
  <FramesDialog :title="t('Stack Queue')" width="min(720px, 94%)" @close="close()">
    <div v-if="queue" class="queue">
      <div class="bar">
        <button type="button" class="btn" @click="addFoldersToQueue()">{{ t("Add Projects…") }}</button>
        <button type="button" class="btn" @click="addOpenProjectToQueue()">{{ t("Add to Stack Queue") }}</button>
        <button type="button" class="btn" :disabled="!queue.hasFinished" @click="queueCommand(api.queueClearFinished)">{{ t("Clear Finished") }}</button>
        <span class="grow"></span>
        <button v-if="!queue.isWorking" type="button" class="btn primary" :disabled="!queue.canStart" @click="queueCommand(api.queueStart)">{{ t("Start Queue") }}</button>
        <template v-else>
          <button type="button" class="btn" :disabled="queue.isStopping" :title="t('Finish the running project, then wait. Start continues with the next one.')" @click="queueCommand(api.queueStopAfterCurrent)">{{ t("Stop After Current") }}</button>
          <button type="button" class="btn danger" :title="t('Cancel the running project and stop. The waiting projects stay in the queue.')" @click="queueCommand(api.queueCancelAll)">{{ t("Cancel All") }}</button>
        </template>
      </div>
      <p v-if="queue.statusText" class="summary" role="status">{{ queue.statusText }}</p>
      <p v-if="queue.isBlockedByMainStack" class="muted">{{ t("The stack queue is working. This project is stacked after the ones that are in line.") }}</p>
      <div v-if="queue.entries.length === 0" class="empty">
        <h3>{{ t("The stack queue is empty") }}</h3>
        <p class="muted">{{ t("Add project folders here, or drop them on this window. They are stacked one after another while you keep working.") }}</p>
      </div>
      <ul v-else class="entries">
        <li v-for="entry in queue.entries" :key="entry.id" :class="entry.status">
          <div class="head">
            <strong>{{ entry.name }}</strong>
            <span class="state">{{ status(entry) }}</span>
            <button v-if="entry.status === 'running' || entry.status === 'waiting'" type="button" class="fr-btn-ghost" :aria-label="t('Cancel %@', entry.name)" @click="queueCommand(() => api.queueCancel(entry.id))">{{ t("Cancel") }}</button>
            <button v-if="canRemove(entry)" type="button" class="fr-btn-ghost" :aria-label="t('Remove %@ from the queue', entry.name)" @click="queueCommand(() => api.queueRemove(entry.id))">{{ t("Remove") }}</button>
          </div>
          <div v-if="entry.status === 'running'" class="bar-line">
            <div class="progress" role="progressbar" :aria-label="entry.name" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="Math.round((entry.fraction ?? 0) * 100)"><div class="fill" :style="{ width: barWidth(entry.fraction ?? 0) }"></div></div>
            <span class="muted">{{ entry.stepName }}</span>
          </div>
          <p v-if="entry.status === 'failed' && entry.message" class="failed">{{ entry.message }}</p>
          <p v-if="entry.savedStateOnly" class="muted">{{ t("Open in the main window with unsaved changes: the queue stacks the saved state.") }}</p>
          <ul v-if="entry.warnings.length > 0" class="warnings"><li v-for="(warning, index) in entry.warnings" :key="index">{{ warning }}</li></ul>
          <button v-if="entry.status === 'finished' && entry.resultPaths.length > 0" type="button" class="fr-btn-ghost" :aria-label="t('Show %@ in Finder', entry.name)" @click="reveal(entry.resultPaths)">{{ t("Show in Finder") }}</button>
        </li>
      </ul>
    </div>
    <footer><button type="button" class="btn" data-initial @click="close()">{{ t("Done") }}</button></footer>
  </FramesDialog>
</template>

<style scoped>
.queue {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  min-height: 12rem;
  overflow: auto;
}
.bar {
  display: flex;
  gap: var(--s-8);
  align-items: center;
  flex-wrap: wrap;
}
.grow {
  flex: 1;
}
.summary {
  margin: 0;
  font-weight: var(--fw-strong);
}
.muted {
  color: var(--muted);
  margin: 0;
}
.empty h3 {
  margin: 0 0 var(--s-4);
}
.entries,
.warnings {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
.entries > li {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
  padding: var(--s-8);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
.head {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.state {
  margin-left: auto;
  color: var(--muted);
}
.running .state {
  color: var(--accent-ink);
}
.failed {
  color: var(--danger);
  margin: 0;
}
.warnings {
  color: var(--warning);
  font-size: var(--fs-s);
}
.bar-line {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.progress {
  flex: 1;
  height: 6px;
  background: var(--field);
  border-radius: var(--r-pill);
  overflow: hidden;
}
.fill {
  height: 100%;
  background: var(--accent);
}
footer {
  display: flex;
  justify-content: flex-end;
}
.entries .fr-btn-ghost {
  align-self: flex-start;
}
</style>
