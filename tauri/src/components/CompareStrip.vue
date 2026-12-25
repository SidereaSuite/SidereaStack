<script setup lang="ts">
import { computed } from "vue";
import { decimalText, t } from "../i18n";
import { setBlinkInterval, state, toggleBlink, toggleLink, activateWindow } from "../state";
import { isRunning, stack, useVariant } from "../stack/state";
import Icon from "./Icon.vue";

// The strip under the title bar of a window that is compared with others (SIDEREA-159): the name of the image shown, Link or Unlink, Blink
// and the time each image stays. Which windows follow which, and the order and the timing of the blink, are rules of Rust.
const props = defineProps<{ windowId: string; active: boolean }>();

const group = computed(() => state.groups.find((entry) => entry.windows.includes(props.windowId)));
const linked = computed(() => group.value?.isLinked ?? false);
const blinking = computed(() => state.blink !== null && state.blinkLead === props.windowId);
const paused = computed(() => blinking.value && state.blink?.isRunning === false);
const shownName = computed(() => {
  const id = blinking.value && state.blink ? state.blink.current : props.windowId;
  return state.windows[id]?.doc.name ?? "";
});
// The variant of the result the strip shows, and "Use This Variant" (SIDEREA-259): the variant's calibration becomes the project's.
const shownId = computed(() => (blinking.value && state.blink ? state.blink.current : props.windowId));
const tag = computed(() => stack.tags[state.windows[shownId.value]?.doc.path ?? ""] ?? null);
const label = computed(() => tag.value?.name ?? (group.value?.windows.some((id) => stack.tags[state.windows[id]?.doc.path ?? ""]) ? t("Project") : shownName.value));
const INTERVALS = [0.5, 1, 1.5, 2];

async function act(work: () => Promise<void>): Promise<void> {
  await activateWindow(props.windowId);
  await work();
}
</script>

<template>
  <div class="strip" :class="{ inactive: !active }" role="toolbar" :aria-label="t('Compare')">
    <Icon name="layers" />
    <span class="name" :title="shownName">{{ label }}</span>
    <template v-if="tag">
      <span v-if="tag.adopted" class="inuse" :aria-label="t('Variant in use')">{{ t("In use") }}</span>
      <button v-if="tag.adopted && tag.hasOthers" class="pill" :title="t('Delete the results of the other variants')" @click="act(async () => void (stack.discardAsk = state.windows[shownId]?.doc.path ?? null))">
        <Icon name="x" />{{ t("Discard Other Variants") }}
      </button>
      <button v-else-if="!tag.adopted" class="pill on" :disabled="isRunning()" :title="t('Make this variant’s sessions, flats, darks and bias the project’s, and this result the image to work on')" @click="act(() => useVariant(tag?.id ?? ''))">
        <Icon name="check" />{{ t("Use This Variant") }}
      </button>
    </template>
    <button class="pill" :class="{ on: linked }" :aria-pressed="linked" @click="act(() => toggleLink(props.windowId))">
      <Icon name="link" />{{ linked ? t("Unlink") : t("Link") }}
    </button>
    <button class="pill" :class="{ on: blinking }" :aria-pressed="blinking" :title="t('Show the images one after the other (B)')" @click="act(() => toggleBlink(props.windowId))">
      <Icon :name="blinking && !paused ? 'pause' : 'play'" />{{ paused ? t("Paused") : t("Blink") }}
    </button>
    <label class="interval">
      <span class="visually-hidden">{{ t("Seconds per image") }}</span>
      <select :value="state.blinkInterval" :aria-label="t('Seconds per image')" @change="setBlinkInterval(Number(($event.target as HTMLSelectElement).value))">
        <option v-for="seconds in INTERVALS" :key="seconds" :value="seconds">{{ decimalText(seconds, 1) }} s</option>
      </select>
    </label>
  </div>
</template>

<style scoped>
.strip {
  flex: none;
  height: 28px;
  display: flex;
  align-items: center;
  gap: var(--s-6);
  padding: 0 var(--s-8);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
  color: var(--text);
  font-size: var(--fs-s);
}
.strip.inactive {
  color: var(--muted);
}
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pill {
  height: 24px;
  display: inline-flex;
  align-items: center;
  gap: var(--s-4);
  padding: 0 var(--s-8);
  border: var(--hairline) solid color-mix(in srgb, var(--muted) 60%, transparent);
  border-radius: var(--r-pill);
  background: transparent;
  color: var(--muted);
}
.pill.on {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}
.strip.inactive .pill.on {
  background: color-mix(in srgb, var(--accent) 40%, transparent);
  border-color: transparent;
}
.inuse {
  color: var(--ok);
}
.pill:disabled {
  opacity: var(--o-disabled);
}
.interval select {
  height: 24px;
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  color: var(--muted);
  font-size: var(--fs-s);
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
</style>
