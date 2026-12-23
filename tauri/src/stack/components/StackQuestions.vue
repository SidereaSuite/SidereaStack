<script setup lang="ts">
import { onMounted } from "vue";
import { t } from "../../i18n";
import FramesDialog from "../../frames/components/FramesDialog.vue";
import QueueDialog from "./QueueDialog.vue";
import VariantsDialog from "./VariantsDialog.vue";
import { computed } from "vue";
import { discardOtherVariants, listenToStack, stack } from "../state";
import { quitQuestion } from "../lifecycle";

// The question before quitting while something stacks (Swift: the quit alert). Cancel is the first button and the one Return reaches;
// Quit is the destructive one and only a click or Space chooses it. The component also starts listening to the run, so a finished stack
// opens in its window whichever step is showing.
onMounted(() => void listenToStack());
const answer = (quit: boolean): void => quitQuestion.resolve?.(quit);

// What "Use This Variant" could not take over (Swift: the alert of the compare strip).
const adoption = computed(() => stack.adoption);
const adoptionTitle = computed(() => (adoption.value && adoption.value.unadopted.length === 0 && adoption.value.unadoptedSessions.length === 0 ? t("Some frames were excluded") : t("Some choices were not adopted")));
const adoptionParts = computed((): string[] => {
  const value = adoption.value;
  if (!value) return [];
  const parts: string[] = [];
  if (value.unadopted.length > 0) parts.push(t("The project cannot express these choices, so they stay as the project had them:\n%@", value.unadopted.join("\n")));
  if (value.unadoptedSessions.length > 0) parts.push(t("The project could not take over the choice of these sessions, so they stay as they were:\n%@", value.unadoptedSessions.join("\n")));
  if (value.excluded.length > 0) parts.push(t("These calibration frames are no longer used by the session and would have gone to every session without frames of its own, so they are excluded. Include them again in the Frames step if you want them:\n%@", value.excluded.join("\n")));
  return parts;
});
</script>

<template>
  <!-- The queue is a dialog over any step, so it can be seen from wherever the window is (File and Window menus, SIDEREA-259). -->
  <QueueDialog v-if="stack.dialog === 'queue'" />
  <!-- So is the variants dialog (Stack menu, SIDEREA-251). -->
  <VariantsDialog v-if="stack.dialog === 'variants'" />
  <FramesDialog v-if="quitQuestion.resolve" :title="t('Quit While Work Is Running?')" alert @close="answer(false)">
    <p v-for="line in quitQuestion.lines" :key="line" class="line">{{ line }}</p>
    <footer>
      <button type="button" class="btn primary" @click="answer(false)">{{ t("Cancel") }}</button>
      <button type="button" class="btn danger" @click="answer(true)">{{ t("Quit") }}</button>
    </footer>
  </FramesDialog>
  <FramesDialog v-if="adoption" :title="adoptionTitle" alert @close="stack.adoption = null">
    <p v-for="part in adoptionParts" :key="part" class="line pre">{{ part }}</p>
    <footer><button type="button" class="btn primary" @click="stack.adoption = null">{{ t("OK") }}</button></footer>
  </FramesDialog>
  <FramesDialog v-if="stack.discardAsk" :title="t('Discard the other variants?')" alert @close="stack.discardAsk = null">
    <p class="line">{{ t("The results of the other variants are removed from the results folder. The project’s own stack and the variant in use stay.") }}</p>
    <footer>
      <button type="button" class="btn primary" @click="stack.discardAsk = null">{{ t("Cancel") }}</button>
      <button type="button" class="btn danger" @click="discardOtherVariants(stack.discardAsk ?? '')">{{ t("Discard Other Variants") }}</button>
    </footer>
  </FramesDialog>
</template>

<style scoped>
.pre {
  white-space: pre-line;
}
.line {
  margin: 0;
  color: var(--muted);
  line-height: var(--lh-text);
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
