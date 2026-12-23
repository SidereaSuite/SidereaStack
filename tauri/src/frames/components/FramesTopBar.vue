<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import HelpButton from "../../components/HelpButton.vue";
import Icon from "../../components/Icon.vue";
import { stepTopic } from "../../logic/help";
import { nextStep, stepTitle } from "../../logic/workflow";
import { showStep } from "../../state";
import { saveFrames } from "../lifecycle";
import { addFoldersDialog, addFramesDialog, cancelImport, frames, locateMissing, redo, undo } from "../state";

// The bar above the table (Swift `FramesTopBar`): add, save, locate, the summary and the way on. "Next" is the one accent of the bar; adding
// frames is the way on only while there are none.
const snapshot = computed(() => frames.snapshot);
const hasFrames = computed(() => snapshot.value.total > 0);
const next = computed(() => nextStep("frames"));
const summary = computed(() => frames.table?.summary.text ?? snapshot.value.summary);
const importing = computed(() => snapshot.value.importing);

async function save(): Promise<void> {
  try {
    await saveFrames();
  } catch (error) {
    frames.message = String(error);
  }
}
</script>

<template>
  <div class="bar">
    <button type="button" class="btn" :class="{ primary: !hasFrames }" @click="addFramesDialog()">{{ t("Add Frames…") }}</button>
    <button type="button" class="btn" @click="addFoldersDialog()">{{ t("Add Folders…") }}</button>
    <button type="button" class="btn" :disabled="!snapshot.dirty" :title="snapshot.dirty ? t('Save Project') : t('There are no unsaved changes.')" @click="save()">{{ t("Save Project") }}</button>
    <span v-if="snapshot.dirty" class="dirty">{{ t("Unsaved changes") }}</span>
    <span class="history" role="group" :aria-label="t('Undo history')">
      <button type="button" class="ibtn" :disabled="!snapshot.canUndo" :aria-label="snapshot.undoName ? t('Undo %@', snapshot.undoName) : t('Undo')" :title="snapshot.undoName ? t('Undo %@', snapshot.undoName) : t('Undo')" @click="undo()"><Icon name="undo" /></button>
      <button type="button" class="ibtn" :disabled="!snapshot.canRedo" :aria-label="snapshot.redoName ? t('Redo %@', snapshot.redoName) : t('Redo')" :title="snapshot.redoName ? t('Redo %@', snapshot.redoName) : t('Redo')" @click="redo()"><Icon name="redo" /></button>
    </span>
    <button
      v-if="snapshot.missingCount > 0"
      type="button"
      class="btn"
      :title="t('Choose the folder the missing frames were moved to. Frames with the same file name are linked again.')"
      @click="locateMissing()"
    >
      {{ t("Locate Missing Frames…") }}
    </button>
    <span v-if="snapshot.relinkNote" class="fr-muted note" :title="snapshot.relinkNote">{{ snapshot.relinkNote }}</span>
    <span v-if="importing" class="progress" role="status" aria-live="polite">
      {{ t("Adding frames %lld / %lld", importing[0], importing[1]) }}
      <button type="button" class="fr-btn-ghost stop" :aria-label="t('Cancel Adding Frames')" :title="t('Cancel Adding Frames')" @click="cancelImport()"><Icon name="x" size="10px" /></button>
    </span>
    <span class="fr-muted summary" :title="summary">{{ summary }}</span>
    <span class="grow"></span>
    <HelpButton :topic="stepTopic('frames')" :label="t('Help for the %@ step', stepTitle('frames'))" />
    <button v-if="next" type="button" class="btn primary" @click="showStep(next)">{{ t("Next: %@", stepTitle(next)) }}</button>
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  padding: var(--s-8) var(--s-12);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
  min-width: 0;
}
.dirty {
  color: var(--accent-ink);
  white-space: nowrap;
}
.history {
  display: flex;
}
.ibtn {
  width: var(--h-btn);
  height: var(--h-btn);
  display: flex;
  align-items: center;
  justify-content: center;
  border: 0;
  background: transparent;
  color: var(--icon);
  border-radius: var(--r);
  padding: 0;
}
.ibtn:hover:not(:disabled) {
  background: var(--raised-h);
}
.ibtn:disabled {
  opacity: var(--o-disabled);
}
.note,
.summary {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.summary {
  margin-left: var(--s-6);
}
.progress {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  color: var(--accent-ink);
  white-space: nowrap;
}
.stop {
  padding: 0 var(--s-4);
  height: 20px;
}
.grow {
  flex: 1;
}
</style>
