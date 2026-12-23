<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";

// The frame of the dialogs of the Frames step: a scrim, a titled box, Escape closes it. `alert` is for a question about something that cannot be
// undone: Return never confirms there (the button that is focused when the dialog opens is Cancel, and Return on the box does nothing).
const props = withDefaults(defineProps<{ title: string; width?: string; alert?: boolean; labelledBy?: string }>(), { width: "var(--w-dialog)", alert: false, labelledBy: "" });
const emit = defineEmits<{ close: [] }>();
const box = ref<HTMLElement | null>(null);

function onKey(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    emit("close");
  } else if (event.key === "Enter" && props.alert && !(event.target instanceof HTMLButtonElement)) {
    // Return on the box of a question does not choose anything.
    event.preventDefault();
    event.stopPropagation();
  } else if (event.key === "Tab") {
    // Focus stays inside the dialog.
    const focusable = [...(box.value?.querySelectorAll<HTMLElement>("button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex='0']") ?? [])];
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
}
onMounted(() => {
  window.addEventListener("keydown", onKey, true);
  // The first button of an alert is Cancel; any other dialog starts on its first field.
  const target = box.value?.querySelector<HTMLElement>(props.alert ? "[data-initial], button" : "[data-initial], input, select, textarea, button");
  target?.focus();
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKey, true));
</script>

<template>
  <div class="scrim" @click.self="emit('close')">
    <div ref="box" class="box" :style="{ width }" :role="alert ? 'alertdialog' : 'dialog'" aria-modal="true" :aria-label="title">
      <h2 class="head">{{ title }}</h2>
      <slot />
    </div>
  </div>
</template>

<style scoped>
.scrim {
  position: fixed;
  inset: 0;
  z-index: 20;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--scrim);
}
.box {
  display: flex;
  flex-direction: column;
  gap: var(--s-12);
  max-width: 94%;
  max-height: 92%;
  padding: var(--s-16);
  background: var(--panel);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
}
.head {
  margin: 0;
  font-size: var(--fs-l);
  font-weight: var(--fw-strong);
}
</style>
