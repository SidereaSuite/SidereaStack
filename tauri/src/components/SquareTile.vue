<script setup lang="ts">
// The look every square tile of the tool panel shares (module tiles, the image action tiles): fill `raised` (`accent-soft` and an `accent`
// border while open), corners `r-l`, a `line-strong` line while the pointer is over it, the `accent` focus ring outside it.
withDefaults(defineProps<{ open?: boolean; disabled?: boolean; title?: string }>(), { open: undefined, disabled: false, title: undefined });
defineEmits<{ click: [] }>();
</script>

<template>
  <button class="square" :class="{ open }" :disabled="disabled" :title="title" :aria-pressed="open === undefined ? undefined : open" @click="$emit('click')">
    <slot />
  </button>
</template>

<style scoped>
.square {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 0;
  padding: 0;
  background: var(--raised);
  border: var(--hairline) solid transparent;
  border-radius: var(--r-l);
  color: var(--text);
}
.square:hover:not(:disabled):not(.open) {
  border-color: color-mix(in srgb, var(--line-strong) 55%, transparent);
}
.square.open {
  background: var(--accent-soft);
  border: var(--tile-border) solid var(--accent);
}
.square:disabled {
  opacity: var(--o-disabled);
}
.square:focus-visible {
  outline: var(--focus-w) solid var(--accent);
  outline-offset: calc(var(--focus-offset) + 1px);
}
</style>
