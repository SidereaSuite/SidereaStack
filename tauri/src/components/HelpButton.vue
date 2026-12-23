<script setup lang="ts">
import { computed } from "vue";
import { openHelp } from "../help";
import type { HelpTopic } from "../logic/help";
import Icon from "./Icon.vue";

// The help button of a workflow step or a module (SIDEREA-258): opens the page of the docs that explains it, in the help window.
const props = defineProps<{ topic: HelpTopic; label: string }>();
const title = computed(() => props.label);
</script>

<template>
  <button type="button" class="help-button" :title="title" :aria-label="title" @click="openHelp(topic)">
    <Icon name="info" />
  </button>
</template>

<style scoped>
.help-button {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: var(--h-btn);
  height: var(--h-btn);
  padding: 0;
  color: var(--icon);
  background: transparent;
  border: 0;
  border-radius: var(--r);
  cursor: default;
}
.help-button:hover {
  background: var(--raised-h);
}
</style>
