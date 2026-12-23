<script setup lang="ts">
import { computed } from "vue";
import { isProcessing, modulesInStep, nextStep, stepTitle } from "../logic/workflow";
import { t } from "../i18n";
import { exportAs, showStep, state } from "../state";
import { stepTopic } from "../logic/help";
import { shortcutText } from "../commands";
import HelpButton from "./HelpButton.vue";
import ImageSection from "./ImageSection.vue";
import ModuleTileGrid from "./ModuleTileGrid.vue";

// The panel left of the image: what the open workflow step offers. A processing step (Linear, Stretch, Finish) shows its modules as square
// tiles in the recommended order, Export the files it writes. Frames, Analyze and Stack follow with the stacking tickets of the rewrite.
const modules = computed(() => modulesInStep(state.step, state.modules));
const next = computed(() => nextStep(state.step));
</script>

<template>
  <nav class="tools" :aria-label="t('%@ tools', stepTitle(state.step))">
    <header class="head">
      <h2>{{ stepTitle(state.step) }}</h2>
      <HelpButton :topic="stepTopic(state.step)" :label="t('Help for the %@ step', stepTitle(state.step))" />
    </header>
    <div class="scroll">
      <template v-if="isProcessing(state.step)">
        <ImageSection />
        <p v-if="modules.length === 0" class="note">{{ t("No modules in this step yet.") }}</p>
        <div v-else class="modules"><ModuleTileGrid :modules="modules" /></div>
      </template>
      <template v-else-if="state.step === 'export'">
        <ImageSection />
        <div class="export">
          <p class="note">{{ t("Writes the current state of the image with its display stretch baked in.") }}</p>
          <button class="btn" :disabled="!state.doc || state.busy" @click="exportAs('tiff16')">{{ t("Export TIFF (16 bit)…") }} ({{ shortcutText("file.exportTiff") }})</button>
          <button class="btn" :disabled="!state.doc || state.busy" @click="exportAs('png16')">{{ t("Export PNG (16 bit)…") }}</button>
        </div>
      </template>
      <p v-else class="note">
        {{ t("%@ works on the frames of a stack. It is not part of this window yet: the stacking steps follow with the stacking tickets of the Rust rewrite.", stepTitle(state.step)) }}
      </p>
    </div>
    <footer v-if="next" class="foot">
      <button class="btn primary" @click="showStep(next)">{{ t("Next: %@", stepTitle(next)) }}</button>
    </footer>
  </nav>
</template>

<style scoped>
.tools {
  display: flex;
  flex-direction: column;
  min-height: 0;
  /* The inspector gets what the tiles leave: the tiles never take more than this share of the column. */
  max-height: 62%;
  background: var(--panel);
  border-bottom: var(--hairline) solid var(--line);
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: var(--h-row);
  padding: 0 var(--s-4) 0 var(--s-12);
  border-bottom: var(--hairline) solid var(--line);
}
h2 {
  margin: 0;
  font-size: var(--fs-s);
  font-weight: var(--fw-strong);
  color: var(--muted);
  text-transform: uppercase;
}
.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}
.modules {
  padding: var(--s-12);
}
.note {
  margin: 0;
  padding: var(--s-12);
  color: var(--muted);
  font-size: var(--fs);
}
.export {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--s-8);
  padding: var(--s-12);
}
.export .note {
  padding: 0;
}
.foot {
  display: flex;
  justify-content: flex-end;
  padding: var(--s-8) var(--s-12);
  border-top: var(--hairline) solid var(--line);
}
</style>
