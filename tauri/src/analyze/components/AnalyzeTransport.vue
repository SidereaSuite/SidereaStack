<script setup lang="ts">
import { computed } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { withShortcut } from "../../commands";
import { SPEED } from "../logic/transport";
import { analyze, runTransport, setPlaying, setSpeed, shownUrl, toggleExcludeShown } from "../state";

// The transport under the preview (Swift `FrameTransport`): Previous, Play or Pause, Next, the speed, Skip excluded, and leaving the shown
// frame out of the stack. The single keys (← → Space X) act where the table or the image has the focus (`transportAction`); the Frame menu
// has the same commands with shortcuts that work anywhere in the step.
const hasFrames = computed(() => analyze.rows.length > 0);
const excluded = computed(() => {
  const url = shownUrl();
  return url !== null && analyze.rows.some((row) => row.url === url && row.isExcluded);
});
const playTitle = computed(() => withShortcut(analyze.playing ? t("Pause") : t("Play"), "frame.play"));
</script>

<template>
  <section class="transport" :aria-label="t('Playback')">
    <div class="line">
      <button type="button" class="tbtn" :disabled="!hasFrames" :title="withShortcut(t('Previous Frame'), 'frame.previous')" :aria-label="t('Previous Frame')" @click="runTransport('previous')">
        <Icon name="prev" size="14px" />
      </button>
      <button type="button" class="tbtn" :disabled="!hasFrames" :title="playTitle" :aria-label="analyze.playing ? t('Pause') : t('Play')" :aria-pressed="analyze.playing" @click="setPlaying(!analyze.playing)">
        <Icon :name="analyze.playing ? 'pause' : 'play'" size="14px" />
      </button>
      <button type="button" class="tbtn" :disabled="!hasFrames" :title="withShortcut(t('Next Frame'), 'frame.next')" :aria-label="t('Next Frame')" @click="runTransport('next')">
        <Icon name="next" size="14px" />
      </button>
      <label class="speed">
        <span class="muted">{{ t("Speed") }}</span>
        <input type="range" :min="SPEED.min" :max="SPEED.max" step="1" :value="analyze.speed" :aria-label="t('Speed')" :aria-valuetext="t('%lld/s', analyze.speed)" @input="setSpeed(Number(($event.target as HTMLInputElement).value))" />
        <span class="muted value">{{ t("%lld/s", analyze.speed) }}</span>
      </label>
    </div>
    <div class="line">
      <label class="check">
        <input v-model="analyze.skipExcluded" type="checkbox" />
        <span>{{ t("Skip excluded") }}</span>
      </label>
      <span class="grow"></span>
      <button type="button" class="btn" :disabled="!hasFrames || shownUrl() === null" :title="t('Shortcut: X while the table or the image has the focus, ⌘E in the Frame menu')" @click="toggleExcludeShown()">
        {{ excluded ? t("Include in Stack") : t("Exclude from Stack") }}
      </button>
    </div>
  </section>
</template>

<style scoped>
.transport {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding: var(--s-8) var(--s-12);
  background: var(--chrome);
  border-top: var(--hairline) solid var(--line);
  font-size: var(--fs-s);
}
.line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s-8);
  min-width: 0;
}
.tbtn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  width: var(--h-btn);
  height: var(--h-btn);
  padding: 0;
  color: var(--text);
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
.tbtn:hover:not(:disabled) {
  background: var(--raised-h);
}
.tbtn:disabled {
  opacity: var(--o-disabled);
}
.speed,
.check {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  white-space: nowrap;
}
.speed input {
  width: 96px;
}
.value {
  min-width: 2.5em;
}
.muted {
  color: var(--muted);
}
.grow {
  flex: 1;
}
.line > .btn {
  flex: none;
}
</style>
