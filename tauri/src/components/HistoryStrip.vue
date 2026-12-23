<script setup lang="ts">
import { computed } from "vue";
import { t } from "../i18n";
import { stripItems } from "../logic/history";
import { jumpTo, openCopySteps, pasteSteps, state } from "../state";
import { menuContext, runCommand, withShortcut } from "../commands";
import Icon from "./Icon.vue";
import ModuleIcon from "./ModuleIcon.vue";

// The history strip below the image: the original and one entry per applied step, each with the icon of its module; a click jumps there,
// Undo and Redo walk along it. Copy Steps (SIDEREA-223) lists the steps with a check mark each, Paste Steps applies the copied ones to
// the open image; a right click on an entry copies the steps up to it.
const items = computed(() =>
  state.session
    ? stripItems(
        state.session,
        (moduleId) => state.modules.find((module) => module.id === moduleId)?.icon ?? "history",
        (moduleId, recorded) => state.modules.find((module) => module.id === moduleId)?.name ?? recorded,
      )
    : [],
);
// Undo and Redo act on what the menu items would (in paint mode the strokes of the mask, SIDEREA-267), with their state and title.
const undoItem = computed(() => menuContext().undo);
const redoItem = computed(() => menuContext().redo);
const canCopy = computed(() => (state.session?.active ?? 0) > 0 && !state.busy);
const canPaste = computed(() => state.clipboardLength > 0 && state.doc !== null && !state.busy);
</script>

<template>
  <div v-if="state.doc" class="strip">
    <div class="seg" role="group" :aria-label="t('Undo and redo')">
      <button :disabled="!undoItem.enabled" :title="withShortcut(undoItem.title, 'edit.undo')" :aria-label="undoItem.title" @click="runCommand('edit.undo', 'menu')"><Icon name="undo" /></button>
      <button :disabled="!redoItem.enabled" :title="withShortcut(redoItem.title, 'edit.redo')" :aria-label="redoItem.title" @click="runCommand('edit.redo', 'menu')"><Icon name="redo" /></button>
    </div>
    <div class="entries" role="list" :aria-label="t('History')">
      <button
        v-for="item in items"
        :key="item.position"
        class="entry"
        :class="item.state"
        role="listitem"
        :aria-current="item.state === 'current' ? 'step' : undefined"
        :disabled="state.busy"
        :title="item.note ? t('%@: %@', item.label, item.note) : item.position === 0 ? t('Original') : t('%@ (right click: copy the steps up to here)', item.label)"
        @click="jumpTo(item.position)"
        @contextmenu.prevent="item.position > 0 && openCopySteps(item.position)"
      >
        <Icon v-if="item.position === 0" name="image" />
        <ModuleIcon v-else :name="item.icon" :neutral="item.state === 'current' ? 'var(--text)' : 'var(--icon)'" />
        <span>{{ item.label }}</span>
      </button>
    </div>
    <div class="actions">
      <button class="btn" :disabled="!canCopy" :title="t('Choose steps of this image to copy')" @click="openCopySteps()">{{ t("Copy Steps…") }}</button>
      <button class="btn" :disabled="!canPaste" :title="canPaste ? t('Apply the %lld copied steps to this image', state.clipboardLength) : t('Nothing is copied')" @click="pasteSteps()">
        {{ t("Paste Steps") }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.strip {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  height: var(--history-h);
  padding: 0 var(--s-12);
  background: var(--chrome);
  border-top: var(--hairline) solid var(--line);
}
.seg button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.entries {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: var(--s-6);
  overflow-x: auto;
}
.entry {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: var(--s-6);
  height: var(--h-btn);
  padding: 0 var(--s-12) 0 var(--s-8);
  background: var(--raised);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
}
.entry.current {
  background: var(--accent-soft);
  color: var(--accent-ink);
  border-color: var(--accent);
  font-weight: var(--fw-strong);
}
.entry.undone {
  color: var(--off);
  border-style: dashed;
}
.actions {
  display: flex;
  gap: var(--s-6);
}
</style>
