<script setup lang="ts">
import { t } from "../i18n";
import { computed, nextTick, ref } from "vue";
import { activeLayout } from "../logic/canvas";
import { addDesktop, renameDesktop, requestRemoveDesktop, selectDesktop, state } from "../state";

// The desktops at the right end of the status bar: one tile per desktop with its number and name, a dot while it holds windows, and a dashed
// tile that adds one (hidden at nine). A double click renames, a right click offers switch, new and remove. The rules (limits, names,
// where the windows of a removed desktop go) are `CanvasDesktops` in Rust; this only draws them.
const canvas = computed(() => state.canvas);
const shown = computed(() => canvas.value.activeIndex);
const hasWindows = (index: number): boolean => (canvas.value.desktops[index]?.windows.length ?? 0) > 0;
const nameOf = (index: number): string => canvas.value.names[index] ?? "";
const labelOf = (index: number): string => canvas.value.labels[index] ?? String(index + 1);

const renaming = ref<number | null>(null);
const draft = ref("");
const field = ref<HTMLInputElement | null>(null);
const menu = ref<{ index: number; x: number; y: number } | null>(null);

async function startRename(index: number): Promise<void> {
  menu.value = null;
  renaming.value = index;
  draft.value = nameOf(index);
  await nextTick();
  field.value?.focus();
  field.value?.select();
}
async function finishRename(commit: boolean): Promise<void> {
  const index = renaming.value;
  renaming.value = null;
  if (commit && index !== null) await renameDesktop(index, draft.value);
}

function openMenu(event: MouseEvent, index: number): void {
  menu.value = { index, x: event.clientX, y: event.clientY };
}

/** Removing a desktop with windows asks where they go (`AppDialogs.vue`); without windows it just goes. */
async function remove(index: number): Promise<void> {
  menu.value = null;
  await requestRemoveDesktop(index);
}

const windowsHere = computed(() => activeLayout(canvas.value).windows.length);
</script>

<template>
  <div class="switcher" role="group" :aria-label="t('Desktops')" @pointerdown.self="menu = null">
    <template v-for="(_, index) in canvas.desktops" :key="index">
      <input
        v-if="renaming === index"
        ref="field"
        v-model="draft"
        class="rename"
        :aria-label="t('Desktop name')"
        @keydown.enter="finishRename(true)"
        @keydown.escape="finishRename(false)"
        @blur="finishRename(true)"
      />
      <button
        v-else
        class="tile"
        :class="{ on: index === shown }"
        :style="{ maxWidth: `${canvas.nameWidth + 40}px` }"
        :title="labelOf(index)"
        :aria-label="index === shown ? t('Desktop %@, shown', labelOf(index)) : t('Desktop %@', labelOf(index))"
        :aria-pressed="index === shown"
        @click="selectDesktop(index)"
        @dblclick="startRename(index)"
        @contextmenu.prevent="openMenu($event, index)"
      >
        <span class="num mono">{{ index + 1 }}</span>
        <span v-if="nameOf(index)" class="name" :style="{ maxWidth: `${canvas.nameWidth}px` }">{{ nameOf(index) }}</span>
        <span v-if="hasWindows(index)" class="dot" aria-hidden="true"></span>
      </button>
    </template>
    <button v-if="canvas.canAdd" class="tile add" :title="t('New Desktop')" :aria-label="t('New Desktop')" @click="addDesktop()">+</button>
    <span class="visually-hidden" role="status">{{ t("%lld windows on this desktop", windowsHere) }}</span>

    <div v-if="menu" class="menu" :style="{ left: `${menu.x}px`, bottom: `calc(100vh - ${menu.y}px)` }" role="menu" @mouseleave="menu = null">
      <button role="menuitem" @click="selectDesktop(menu.index); menu = null">{{ t("Switch to %@", labelOf(menu.index)) }}</button>
      <button role="menuitem" @click="startRename(menu.index)">{{ t("Rename…") }}</button>
      <button role="menuitem" :disabled="!canvas.canAdd" @click="addDesktop(); menu = null">{{ t("New Desktop") }}</button>
      <button role="menuitem" :disabled="!canvas.canRemove" @click="remove(menu.index)">{{ t("Remove Desktop") }}</button>
    </div>
  </div>
</template>

<style scoped>
.switcher {
  display: flex;
  align-items: center;
  gap: var(--s-4);
}
.tile {
  position: relative;
  min-width: 32px;
  height: 24px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--s-4);
  padding: 0 var(--s-6);
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  color: var(--muted);
  font-size: var(--fs-s);
}
.tile.on {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}
.num {
  font-weight: var(--fw-strong);
}
.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--fw-strong);
}
.dot {
  position: absolute;
  top: 2px;
  right: 2px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--ok);
}
.tile.on .dot {
  background: var(--on-accent);
}
.tile.add {
  border-style: dashed;
  background: transparent;
}
.rename {
  width: 160px;
  height: 24px;
  padding: 0 var(--s-6);
  background: var(--field);
  border: var(--hairline) solid var(--accent);
  border-radius: var(--r);
  color: var(--text);
}
.menu {
  position: fixed;
  z-index: 2000;
  display: flex;
  flex-direction: column;
  min-width: 180px;
  padding: var(--s-4);
  background: var(--raised);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  box-shadow: var(--shadow);
}
.menu button {
  text-align: left;
  padding: var(--s-6) var(--s-8);
  border: 0;
  background: transparent;
  border-radius: var(--r);
}
.menu button:hover:not(:disabled) {
  background: var(--raised-h);
}
.menu button:disabled {
  opacity: var(--o-disabled);
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
</style>
