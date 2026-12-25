<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "../../components/Icon.vue";

// A context menu: items, headings and separators in one list (the Swift app nests the session and tile choices in submenus; here they are a
// heading and the choices below it, which a keyboard reaches without opening anything). Arrow keys move, Return or Space chooses, Escape and
// a click outside close. The menu opens at the pointer and stays inside the window.
export type MenuEntry =
  | { kind: "item"; label: string; run: () => void; checked?: boolean; mixed?: boolean; disabled?: boolean; danger?: boolean }
  | { kind: "heading"; label: string }
  | { kind: "separator" };

const props = defineProps<{ x: number; y: number; entries: MenuEntry[]; label: string }>();
const emit = defineEmits<{ close: [] }>();
const box = ref<HTMLElement | null>(null);
const position = ref({ left: props.x, top: props.y });
const active = ref(-1);

const enabled = (index: number): boolean => {
  const entry = props.entries[index];
  return entry?.kind === "item" && !entry.disabled;
};
function step(delta: number): void {
  const count = props.entries.length;
  for (let offset = 1; offset <= count; offset++) {
    const index = (((active.value + delta * offset) % count) + count) % count;
    if (enabled(index)) {
      active.value = index;
      return;
    }
  }
}
function choose(index: number): void {
  const entry = props.entries[index];
  if (entry?.kind !== "item" || entry.disabled) return;
  emit("close");
  entry.run();
}
function onKey(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    emit("close");
  } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    event.stopPropagation();
    step(event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    event.stopPropagation();
    choose(active.value);
  } else if (event.key === "Tab") {
    event.preventDefault();
  }
}
function onOutside(event: MouseEvent): void {
  if (!box.value?.contains(event.target as Node)) emit("close");
}
onMounted(async () => {
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("mousedown", onOutside, true);
  await nextTick();
  const rect = box.value?.getBoundingClientRect();
  if (rect) {
    position.value = {
      left: Math.max(4, Math.min(props.x, window.innerWidth - rect.width - 4)),
      top: Math.max(4, Math.min(props.y, window.innerHeight - rect.height - 4)),
    };
  }
  step(1);
  box.value?.focus();
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKey, true);
  window.removeEventListener("mousedown", onOutside, true);
});
</script>

<template>
  <div ref="box" class="menu" role="menu" tabindex="-1" :aria-label="label" :style="{ left: position.left + 'px', top: position.top + 'px' }" @contextmenu.prevent>
    <template v-for="(entry, index) in entries" :key="index">
      <div v-if="entry.kind === 'separator'" class="sep" role="separator"></div>
      <div v-else-if="entry.kind === 'heading'" class="heading" role="presentation">{{ entry.label }}</div>
      <button
        v-else
        type="button"
        role="menuitemcheckbox"
        class="item"
        :class="{ on: active === index, danger: entry.danger }"
        :aria-checked="entry.mixed ? 'mixed' : (entry.checked ?? false)"
        :disabled="entry.disabled"
        @mouseenter="enabled(index) && (active = index)"
        @click="choose(index)"
      >
        <span class="mark"><Icon v-if="entry.checked" name="check" size="11px" /><span v-else-if="entry.mixed">–</span></span>
        <span class="text">{{ entry.label }}</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.menu {
  position: fixed;
  z-index: 30;
  min-width: var(--w-menu);
  max-height: calc(100vh - 8px);
  overflow-y: auto;
  padding: var(--s-4);
  background: var(--raised);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
  outline: none;
}
.item {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  width: 100%;
  height: var(--h-field);
  padding: 0 var(--s-8) 0 var(--s-4);
  border: 0;
  border-radius: var(--r);
  background: transparent;
  color: var(--text);
  text-align: left;
}
.item.on {
  background: var(--accent-soft);
}
.item:disabled {
  opacity: var(--o-disabled);
}
.item.danger {
  color: var(--danger);
}
.mark {
  width: 14px;
  flex: none;
  text-align: center;
  color: var(--accent-ink);
}
.text {
  white-space: nowrap;
}
.heading {
  padding: var(--s-6) var(--s-8) var(--s-2) var(--s-24);
  font-size: var(--fs-xs);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.sep {
  height: var(--hairline);
  margin: var(--s-4) 0;
  background: var(--line-strong);
  opacity: 0.4;
}
</style>
