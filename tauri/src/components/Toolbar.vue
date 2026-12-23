<script setup lang="ts">
import { t } from "../i18n";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { APPEARANCES, type Appearance } from "../logic/theme";
import { TEXT_SIZES } from "../logic/scale";
import { formatZoom } from "../logic/format";
import {
  cascadeWindows, fit, openSessionDialog, saveSessionAs, showActualSize, state, tileWindows, toggleBlink, toggleComparison, toggleLinkedChannels,
} from "../state";
import { stepShowsImageWindows } from "../logic/workflow";
import { saveSetting } from "../projectState";
import { appearanceLabel } from "../logic/settings";
import Icon from "./Icon.vue";
import StepBar from "./StepBar.vue";

// The title bar: zoom on the left (after the window buttons), the step bar in the middle, appearance and text size on the right. The window
// has no title bar of its own (`titleBarStyle: Overlay`), so the empty parts of this bar move the window.
// `start`: the start screen is up (no project, no image). Like the Swift start dialog it shows none of the workspace: no zoom, window tools or steps.
const props = defineProps<{ appearance: Appearance; start: boolean }>();
const emit = defineEmits<{ appearance: [value: Appearance] }>();

// Below this window width (scaled with the text size, like `stepBarCompactBelow` of the Swift app, but higher: this toolbar has more in it) only the open step shows its name.
const width = ref(window.innerWidth);
const compact = (): boolean => width.value < parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--step-compact-below") || "1500");
const onResize = (): void => {
  width.value = window.innerWidth;
};
onMounted(() => window.addEventListener("resize", onResize));
onBeforeUnmount(() => window.removeEventListener("resize", onResize));

// The Linked Channels switch (SIDEREA-268) belongs to a color image on screen; it needs the stretch, which is what it links.
const showsLinked = computed(() => state.doc?.channels === 3 && stepShowsImageWindows(state.step, state.project !== null));
</script>

<template>
  <header class="toolbar" data-tauri-drag-region>
    <template v-if="!props.start">
    <div class="seg" role="group" :aria-label="t('Zoom')">
      <button :class="{ on: state.fitted }" :disabled="!state.doc" @click="fit()">{{ t("Fit") }}</button>
      <button :class="{ on: !state.fitted && state.view.scale === 1 }" :disabled="!state.doc" @click="showActualSize()">100 %</button>
    </div>
    <span class="zoom mono" data-tauri-drag-region>{{ state.doc ? formatZoom(state.view.scale) : "" }}</span>
    <button
      v-if="showsLinked"
      class="tool"
      :class="{ on: state.doc?.linkedChannels }"
      :title="state.doc?.autoStretch ? t('Linked Channels: one shared stretch curve for red, green and blue keeps the color balance; off stretches each channel on its own') : t('Linked Channels needs Auto-Stretch to be on.')"
      :aria-label="t('Linked Channels')"
      :aria-pressed="state.doc?.linkedChannels"
      :disabled="!state.doc?.autoStretch"
      @click="toggleLinkedChannels()"
    ><Icon name="channels" /></button>
    <div class="group" role="group" :aria-label="t('Windows')">
      <button class="tool" :title="t('Tile Windows')" :aria-label="t('Tile Windows')" :disabled="state.canvas.desktops.every((d) => d.windows.length < 2)" @click="tileWindows()"><Icon name="grid" /></button>
      <button class="tool" :title="t('Cascade Windows')" :aria-label="t('Cascade Windows')" :disabled="state.canvas.desktops.every((d) => d.windows.length < 2)" @click="cascadeWindows()"><Icon name="layers" /></button>
      <button class="tool" :class="{ on: state.groups.length > 0 }" :title="t('Compare the windows of this desktop')" :aria-label="t('Compare Windows')" :aria-pressed="state.groups.length > 0" :disabled="!state.doc" @click="toggleComparison()"><Icon name="link" /></button>
      <button class="tool" :class="{ on: state.blink !== null }" :title="t('Blink Compared Images')" :aria-label="t('Blink')" :aria-pressed="state.blink !== null" :disabled="state.groups.length === 0" @click="toggleBlink()"><Icon name="play" /></button>
      <button class="tool" :title="t('Save the open windows as a session')" :aria-label="t('Save Session…')" :disabled="!state.doc" @click="saveSessionAs()"><Icon name="save" /></button>
      <button class="tool" :title="t('Open Session…')" :aria-label="t('Open Session…')" @click="openSessionDialog()"><Icon name="open" /></button>
    </div>
    </template>
    <span class="spacer" data-tauri-drag-region></span>
    <StepBar v-if="!props.start" :compact="compact()" />
    <span class="spacer" data-tauri-drag-region></span>
    <label class="choice">
      <span class="visually-hidden">{{ t("Appearance") }}</span>
      <select class="menu" :value="props.appearance" :aria-label="t('Appearance')" @change="emit('appearance', ($event.target as HTMLSelectElement).value as Appearance)">
        <option v-for="appearance in APPEARANCES" :key="appearance" :value="appearance">{{ appearanceLabel(appearance) }}</option>
      </select>
    </label>
    <label class="choice">
      <span class="visually-hidden">{{ t("Text Size") }}</span>
      <select class="menu" :value="state.textSize" :aria-label="t('Text Size')" :title="t('Text Size')" @change="saveSetting({ textSizePercent: Number(($event.target as HTMLSelectElement).value) })">
        <option v-for="percent in TEXT_SIZES" :key="percent" :value="percent">{{ percent }} %</option>
      </select>
    </label>
  </header>
</template>

<style scoped>
.toolbar {
  height: var(--toolbar);
  display: flex;
  align-items: center;
  /* The gaps give way in a narrow window (12 pt from 1500 pt on, 8 pt at 1000 pt), so everything stays in the bar at the least window width. */
  gap: clamp(var(--s-4), 0.8vw, var(--s-12));
  min-width: 0;
  /* The window buttons sit in the bar (overlay title bar): keep clear of them. */
  padding: 0 var(--s-12) 0 calc(var(--traffic-lights, 0px) + var(--s-12));
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
}
.spacer {
  flex: 1;
  align-self: stretch;
}
/* The readout may give way (and shows an ellipsis) before anything else is pushed out of the bar. */
.zoom {
  flex: 0 1 var(--w-num);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--muted);
}
.seg,
.group,
.choice {
  flex: none;
}
.group {
  display: flex;
  gap: var(--s-2);
}
.tool {
  width: var(--h-btn);
  height: var(--h-btn);
  display: grid;
  place-items: center;
  padding: 0;
  border: var(--hairline) solid transparent;
  border-radius: var(--r);
  background: transparent;
  color: var(--icon);
}
.tool:hover:not(:disabled) {
  background: var(--raised-h);
}
.tool.on {
  background: var(--accent-soft);
  color: var(--accent-ink);
}
.tool:disabled {
  opacity: var(--o-disabled);
}
.menu {
  height: var(--h-field);
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
</style>
