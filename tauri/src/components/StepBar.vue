<script setup lang="ts">
import { computed } from "vue";
import { t } from "../i18n";
import { historyKey, showStep, state } from "../state";
import { isDone, stepNumber, WORKFLOW_STEPS, type WorkflowStepId } from "../logic/workflow";
import Icon from "./Icon.vue";

// The seven workflow steps as a numbered bar in the title bar. The open step is highlighted, a finished one shows a check mark instead of
// its number; every step can be opened at any time, the order is only a recommendation. Only the open step shows its name when the window
// is too narrow for all seven.
const props = defineProps<{ compact: boolean }>();

const progress = computed(() => ({
  appliedModuleIds: state.session?.history.slice(0, state.session.active).map((entry) => entry.moduleId) ?? [],
  isExported: state.exportedKey !== null && state.exportedKey === historyKey(),
}));

const done = (step: WorkflowStepId): boolean => isDone(step, progress.value, state.modules);
const showsTitle = (step: WorkflowStepId): boolean => !props.compact || state.step === step;
const label = (step: WorkflowStepId, title: string): string =>
  done(step) ? t("%@, step %lld of %lld, done", title, stepNumber(step), WORKFLOW_STEPS.length) : t("%@, step %lld of %lld", title, stepNumber(step), WORKFLOW_STEPS.length);
</script>

<template>
  <nav class="steps" :class="{ compact }" :aria-label="t('Workflow')">
    <template v-for="(step, index) in WORKFLOW_STEPS" :key="step.id">
      <span v-if="index > 0" class="connector" aria-hidden="true"></span>
      <button
        class="pill"
        :class="{ on: state.step === step.id, done: done(step.id) }"
        :aria-current="state.step === step.id ? 'step' : undefined"
        :aria-label="label(step.id, t(step.title))"
        :title="t(step.title)"
        @click="showStep(step.id)"
      >
        <span class="circle">
          <Icon v-if="done(step.id)" name="check" size="calc(var(--step-circle) * 0.7)" />
          <template v-else>{{ stepNumber(step.id) }}</template>
        </span>
        <span v-if="showsTitle(step.id)" class="title">{{ t(step.title) }}</span>
      </button>
    </template>
  </nav>
</template>

<style scoped>
.steps {
  flex: none;
  display: flex;
  align-items: center;
  padding: 0 var(--s-6);
  /* A capsule around the bar, as in the Swift app's toolbar. */
  height: calc(var(--step-pill-h) + 2 * var(--s-4));
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-pill);
}
.connector {
  width: var(--step-connector);
  height: var(--hairline);
  background: var(--line-strong);
  opacity: 0.5;
}
.pill {
  display: inline-flex;
  align-items: center;
  gap: var(--step-gap);
  height: var(--step-pill-h);
  padding: 0 var(--step-pill-pad);
  color: var(--muted);
  background: transparent;
  border: 0;
  border-radius: var(--r-pill);
  white-space: nowrap;
}
.pill:hover:not(.on) {
  color: var(--text);
}
.pill.on {
  color: var(--text);
  background: var(--accent-soft);
}
.circle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: var(--step-circle);
  height: var(--step-circle);
  font-size: var(--fs-xs);
  font-family: var(--font-mono);
  border: var(--hairline) solid var(--muted);
  border-radius: 50%;
  color: var(--muted);
}
.pill.done .circle {
  background: var(--ok);
  border-color: var(--ok);
  color: var(--on-accent);
}
.pill.on .circle {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}
.title {
  font-size: var(--fs);
}
/* Compact (a narrow window): the pills and their connectors sit closer, so the bar leaves room for the rest of the toolbar. */
.compact .pill {
  padding: 0 var(--s-4);
}
.compact .connector {
  width: var(--s-6);
}
</style>
