<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import { t } from "../i18n";
import { confirmCopySteps, state, toggleCopyStep } from "../state";

// The Copy Steps dialog (SIDEREA-223): the steps of the open image's history, each with a check mark. The ticked ones go on the clipboard
// and can be pasted onto another image with the same values. A step that points at another image is listed but cannot be ticked.
function onKey(event: KeyboardEvent): void {
  if (event.key === "Escape") state.copyDialog = null;
}
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div v-if="state.copyDialog" class="scrim" @click.self="state.copyDialog = null">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="copy-title">
      <h2 id="copy-title">{{ t("Copy Steps") }}</h2>
      <p class="hint">{{ t("Tick the steps of “%@” to copy. Paste Steps applies them, in this order, to another image.", state.doc?.name ?? "") }}</p>
      <ul class="steps">
        <li v-for="step in state.copyDialog.steps" :key="step.position">
          <label :class="{ off: !step.copyable }" :title="step.copyable ? undefined : t('This step uses another image and cannot be copied.')">
            <input type="checkbox" :disabled="!step.copyable" :checked="state.copyDialog.selected.includes(step.position)" @change="toggleCopyStep(step.position)" />
            <span class="number mono">{{ step.position }}</span>
            <span class="name">{{ step.moduleName }}</span>
            <span v-if="step.note" class="note">{{ step.note }}</span>
          </label>
        </li>
      </ul>
      <footer>
        <button class="btn" @click="state.copyDialog = null">{{ t("Cancel") }}</button>
        <button class="btn primary" :disabled="state.copyDialog.selected.length === 0" @click="confirmCopySteps()">
          {{ t("Copy %lld steps", state.copyDialog.selected.length) }}
        </button>
      </footer>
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
  width: var(--w-dialog);
  max-height: 80%;
  padding: var(--s-16);
  background: var(--panel);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
}
h2 {
  margin: 0;
  font-size: var(--fs-l);
}
.hint {
  margin: 0;
  color: var(--muted);
}
.steps {
  margin: 0;
  padding: 0;
  list-style: none;
  overflow-y: auto;
}
label {
  display: flex;
  align-items: baseline;
  gap: var(--s-8);
  padding: var(--s-4) 0;
}
label.off {
  opacity: var(--o-disabled);
}
.number {
  color: var(--muted);
  min-width: 2ch;
}
.note {
  color: var(--muted);
  font-size: var(--fs-s);
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
