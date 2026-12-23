<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch } from "vue";
import { t } from "../../i18n";
import { state as app } from "../../state";
import "../../frames/frames.css";
import { cancelRun, enterStack, isRunning, refresh, stack, startRun } from "../state";
import RunPanel from "./RunPanel.vue";
import StackOverview from "./StackOverview.vue";
import StackSettings from "./StackSettings.vue";
import StackTopBar from "./StackTopBar.vue";
import VariantsDialog from "./VariantsDialog.vue";

// The Stack step of an open project (SIDEREA-259; Swift `StackStepView`): the settings of the run, the checks that can stop it, the run itself
// with its progress and log, the queue and the variants. The run belongs to Rust: it goes on when this window is hidden or minimized, and the
// window asks for the state when it comes back.
function onKey(event: KeyboardEvent): void {
  const primary = event.metaKey || event.ctrlKey;
  if (!primary) return;
  if (event.key === "Enter" && !isRunning() && !stack.dialog && stack.overview && !stack.overview.blocker) {
    event.preventDefault();
    void startRun();
  } else if (event.key === "." && isRunning()) {
    event.preventDefault();
    void cancelRun();
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKey);
  void enterStack();
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
// Another project is another overview.
watch(() => app.project?.path, () => void refresh());
</script>

<template>
  <div class="stack-step">
    <StackTopBar />
    <p v-if="stack.message" class="message" role="alert">
      {{ stack.message }}
      <button type="button" class="fr-btn-ghost" :aria-label="t('Dismiss')" @click="stack.message = null">{{ t("Dismiss") }}</button>
    </p>
    <div class="split">
      <div class="main">
        <StackOverview />
        <RunPanel />
      </div>
      <StackSettings />
    </div>
    <VariantsDialog v-if="stack.dialog === 'variants'" />
  </div>
</template>

<style scoped>
.stack-step {
  /* Inherited by every check box below, so they follow the accent (and stay red under Red Light). */
  accent-color: var(--accent);
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.split {
  flex: 1;
  min-height: 0;
  display: flex;
}
.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.message {
  margin: 0;
  padding: var(--s-6) var(--s-12);
  background: var(--accent-soft);
  display: flex;
  align-items: center;
  justify-content: space-between;
}
</style>
