<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import { frames } from "../state";
import { questionButtons, type SaveAnswer } from "../logic/lifecycle";
import FramesDialog from "./FramesDialog.vue";

// The questions of the step that wait for an answer: "Save Changes Before Quitting?" (Return presses the first button, which never throws
// anything away), the confirmation before something is deleted (Return never confirms; only a click does) and the question what happens to
// the masters when the library gets another folder.
const buttons = computed(() => (frames.saveQuestion ? questionButtons(frames.saveQuestion.losesMore) : []));
const lines = computed(() => {
  const question = frames.saveQuestion;
  if (!question) return [];
  const out = [t("The project “%@” has unsaved changes.", question.name)];
  if (question.losesMore) out.push(t("Frames are still being added. Quitting stops that."));
  return out;
});

function answer(value: SaveAnswer): void {
  frames.saveQuestion?.resolve(value);
}

async function confirmed(): Promise<void> {
  const confirm = frames.confirm;
  frames.confirm = null;
  if (confirm) await confirm.run();
}
</script>

<template>
  <FramesDialog v-if="frames.saveQuestion" :title="t('Save Changes Before Quitting?')" alert @close="answer('cancel')">
    <p v-for="line in lines" :key="line" class="body fr-muted">{{ line }}</p>
    <footer>
      <button
        v-for="(button, index) in buttons"
        :key="button.answer"
        type="button"
        class="btn"
        :class="{ primary: index === 0, danger: button.isDestructive }"
        @click="answer(button.answer)"
      >
        {{ t(button.label) }}
      </button>
    </footer>
  </FramesDialog>

  <FramesDialog v-if="frames.confirm" :title="frames.confirm.title" alert @close="frames.confirm = null">
    <p class="body fr-muted">{{ frames.confirm.message }}</p>
    <footer>
      <button type="button" class="btn primary" @click="frames.confirm = null">{{ t("Cancel") }}</button>
      <button type="button" class="btn danger" @click="confirmed()">{{ frames.confirm.button }}</button>
    </footer>
  </FramesDialog>

  <FramesDialog v-if="frames.transferQuestion" :title="t('What should happen to the masters in the library now?')" alert @close="frames.transferQuestion.resolve('cancel')">
    <p class="body fr-muted">{{ t("The new folder holds no master library yet. Move the masters there, copy them and keep the old ones, or start with an empty library there. Masters stay in the old folder if you copy them or start empty, and also when a different file with the same name is already in the new folder.") }}</p>
    <footer class="wrap">
      <button type="button" class="btn primary" @click="frames.transferQuestion.resolve('cancel')">{{ t("Cancel") }}</button>
      <button type="button" class="btn" @click="frames.transferQuestion.resolve('none')">{{ t("Start Empty") }}</button>
      <button type="button" class="btn" @click="frames.transferQuestion.resolve('copy')">{{ t("Copy Masters") }}</button>
      <button type="button" class="btn" @click="frames.transferQuestion.resolve('move')">{{ t("Move Masters") }}</button>
    </footer>
  </FramesDialog>
</template>

<style scoped>
.body {
  margin: 0;
  line-height: var(--lh-text);
  /* The question before Clear Project lists what goes, one line each. */
  white-space: pre-line;
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
footer.wrap {
  flex-wrap: wrap;
}
.btn.danger {
  border-color: var(--danger);
  color: var(--danger);
}
</style>
