<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import HelpButton from "../../components/HelpButton.vue";
import { stepTopic } from "../../logic/help";
import { nextStep, stepTitle } from "../../logic/workflow";
import ResourceReadout from "../../monitor/ResourceReadout.vue";
import { addOpenProjectToQueue, cancelRun, change, continueFromStack, isRunning, loadVariants, showQueue, startRun, stack } from "../state";

// The bar above the Stack step (Swift `StackStepView` top bar): Stack or Mosaic, the variants, Start and Cancel, the queue, and the way on.
// The reason Start is off stands next to it as text, not only in a tooltip.
const overview = computed(() => stack.overview);
const running = computed(() => isRunning());
const mosaic = computed(() => overview.value?.settings.mosaic ?? false);
const next = computed(() => nextStep("stack"));
const startLabel = computed(() => (overview.value?.mastersOnly ? t("Build Masters") : mosaic.value ? t("Start Mosaic") : t("Start Stacking")));
const blocker = computed(() => overview.value?.blocker?.message ?? "");
const queueBusy = computed(() => !!stack.queue?.runningFolder && stack.queue.runningFolder === overview.value?.folder);

async function openVariants(): Promise<void> {
  await loadVariants();
  stack.dialog = "variants";
}
const openQueue = showQueue;
</script>

<template>
  <div class="bar">
    <div class="seg" role="radiogroup" :aria-label="t('Stacking mode')" :title="t('Stack: one image from all lights of a field. Mosaic: lights of several fields (tiles) joined into one larger image.')">
      <button type="button" role="radio" :class="{ on: !mosaic }" :aria-checked="!mosaic" :disabled="running" @click="change({ kind: 'mosaic', value: false })">{{ t("stack.mode.stack") }}</button>
      <button type="button" role="radio" :class="{ on: mosaic }" :aria-checked="mosaic" :disabled="running" @click="change({ kind: 'mosaic', value: true })">{{ t("stack.mode.mosaic") }}</button>
    </div>
    <button type="button" class="btn" :disabled="mosaic" :title="mosaic ? t('Stack variants work on plain stacks, not on a mosaic.') : t('Stack the same lights with other flats, darks or bias and compare the results')" @click="openVariants()">
      {{ t("Variants…") }}<span v-if="overview && overview.variants > 0" class="badge">{{ overview.variants }}</span>
    </button>
    <button v-if="!running" type="button" class="btn primary" :disabled="!overview || !!overview.blocker || queueBusy" :title="t('Shortcut: ⌘Return')" @click="startRun()">{{ startLabel }}</button>
    <button v-else type="button" class="btn danger" :title="t('Shortcut: ⌘.')" @click="cancelRun()">{{ t("Cancel") }}</button>
    <button type="button" class="btn" :disabled="!overview" @click="addOpenProjectToQueue()">{{ t("Add to Queue") }}</button>
    <button type="button" class="btn" @click="openQueue()">{{ t("Stack Queue…") }}<span v-if="stack.queue && stack.queue.openCount > 0" class="badge">{{ stack.queue.openCount }}</span></button>
    <span v-if="blocker && !running" class="blocker" role="status">{{ blocker }}</span>
    <span v-else-if="queueBusy" class="blocker" role="status">{{ t("This project is being stacked in the queue.") }}</span>
    <span class="grow"></span>
    <ResourceReadout />
    <HelpButton :topic="stepTopic('stack')" :label="t('Help for the %@ step', stepTitle('stack'))" />
    <button v-if="next" type="button" class="btn" @click="continueFromStack(next)">{{ t("Next: %@", stepTitle(next)) }}</button>
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--s-8);
  padding: var(--s-8) var(--s-12);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
  min-width: 0;
}
.grow {
  flex: 1;
}
.badge {
  margin-left: var(--s-6);
  padding: 0 var(--s-6);
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent-ink);
  font-size: var(--fs-s);
}
.blocker {
  color: var(--warning);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
</style>
