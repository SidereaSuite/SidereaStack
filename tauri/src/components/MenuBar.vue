<script setup lang="ts">
import { t } from "../i18n";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { menuBar, runCommand } from "../commands";
import type { MenuNode } from "../logic/menuModel";

// The menu bar inside the window, for Windows and Linux (the Mac has the system's). It is drawn from the same tree as the Mac's menu, so the
// items, their order, their shortcuts and what is enabled are the same. Click a title to open its menu, move to the next title while one is
// open, Escape or a click outside closes it; the arrow keys walk through the items and Enter chooses.
const open = ref<number | null>(null);
const submenu = ref<string | null>(null);
const root = ref<HTMLElement | null>(null);

function close(): void {
  open.value = null;
  submenu.value = null;
}

function choose(node: MenuNode): void {
  if (node.kind !== "command" || !node.enabled) return;
  close();
  void runCommand(node.id, "menu");
}

function onPointerDown(event: PointerEvent): void {
  if (open.value !== null && root.value && !root.value.contains(event.target as Node)) close();
}

function onKey(event: KeyboardEvent): void {
  if (open.value === null) return;
  const menus = menuBar.value;
  if (event.key === "Escape") close();
  else if (event.key === "ArrowRight" && submenu.value === null) open.value = (open.value + 1) % menus.length;
  else if (event.key === "ArrowLeft" && submenu.value === null) open.value = (open.value + menus.length - 1) % menus.length;
  else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    const items = Array.from(root.value?.querySelectorAll<HTMLElement>('.menu-panel > [role^="menuitem"]:not([aria-disabled="true"])') ?? []);
    const index = items.indexOf(document.activeElement as HTMLElement);
    const next = event.key === "ArrowDown" ? (index + 1) % items.length : (index - 1 + items.length) % items.length;
    items[next]?.focus();
  } else return;
  event.preventDefault();
  event.stopPropagation();
}

onMounted(() => {
  window.addEventListener("pointerdown", onPointerDown, true);
  window.addEventListener("keydown", onKey, true);
});
onBeforeUnmount(() => {
  window.removeEventListener("pointerdown", onPointerDown, true);
  window.removeEventListener("keydown", onKey, true);
});
</script>

<template>
  <nav ref="root" class="menubar" role="menubar" :aria-label="t('Menu')">
    <div v-for="(menu, index) in menuBar" :key="menu.title" class="menu-slot">
      <button
        class="title"
        :class="{ open: open === index }"
        role="menuitem"
        aria-haspopup="menu"
        :aria-expanded="open === index"
        @click="open = open === index ? null : index"
        @pointerenter="open !== null && (open = index)"
      >
        {{ menu.title }}
      </button>
      <div v-if="open === index" class="menu-panel" role="menu" :aria-label="menu.title">
        <template v-for="(node, position) in menu.items" :key="position">
          <hr v-if="node.kind === 'separator'" class="sep" role="separator" />
          <div
            v-else-if="node.kind === 'submenu'"
            class="item has-sub"
            role="menuitem"
            aria-haspopup="menu"
            :aria-disabled="!node.enabled"
            tabindex="-1"
            @pointerenter="submenu = node.title"
            @click="submenu = node.title"
          >
            <span class="label">{{ node.title }}</span>
            <span class="arrow" aria-hidden="true">&#9656;</span>
            <div v-if="submenu === node.title && node.enabled" class="menu-panel sub" role="menu" :aria-label="node.title">
              <template v-for="(inner, innerPosition) in node.items" :key="innerPosition">
                <hr v-if="inner.kind === 'separator'" class="sep" role="separator" />
                <button
                  v-else-if="inner.kind === 'command'"
                  class="item"
                  :role="inner.checked === undefined ? 'menuitem' : 'menuitemcheckbox'"
                  :aria-checked="inner.checked"
                  :aria-disabled="!inner.enabled"
                  @click.stop="choose(inner)"
                >
                  <span class="check" aria-hidden="true">{{ inner.checked ? "✓" : "" }}</span>
                  <span class="label">{{ inner.title }}</span>
                  <span class="key">{{ inner.shortcut ?? "" }}</span>
                </button>
              </template>
            </div>
          </div>
          <button
            v-else-if="node.kind === 'command'"
            class="item"
            :role="node.checked === undefined ? 'menuitem' : 'menuitemcheckbox'"
            :aria-checked="node.checked"
            :aria-disabled="!node.enabled"
            @pointerenter="submenu = null"
            @click="choose(node)"
          >
            <span class="check" aria-hidden="true">{{ node.checked ? "✓" : "" }}</span>
            <span class="label">{{ node.title }}</span>
            <span class="key">{{ node.shortcut ?? "" }}</span>
          </button>
        </template>
      </div>
    </div>
  </nav>
</template>

<style scoped>
.menubar {
  display: flex;
  align-items: stretch;
  height: var(--h-row);
  padding: 0 var(--s-4);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
  font-size: var(--fs);
}
.menu-slot {
  position: relative;
}
.title {
  height: 100%;
  padding: 0 var(--s-8);
  border: 0;
  background: transparent;
  cursor: default;
}
.title:hover,
.title.open {
  background: var(--raised-h);
}
.menu-panel {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 50;
  min-width: var(--w-menu);
  padding: var(--s-4) 0;
  background: var(--panel);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  box-shadow: var(--shadow);
}
.menu-panel.sub {
  top: calc(var(--s-4) * -1);
  left: 100%;
}
.item {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--s-8);
  width: 100%;
  height: var(--h-row);
  padding: 0 var(--s-12) 0 var(--s-4);
  border: 0;
  background: transparent;
  text-align: left;
  white-space: nowrap;
  cursor: default;
}
.item:hover:not([aria-disabled="true"]),
.item:focus-visible {
  background: var(--accent-soft);
}
.item[aria-disabled="true"] {
  opacity: var(--o-disabled);
}
.check {
  width: var(--s-16);
  text-align: center;
  color: var(--accent-ink);
}
.label {
  flex: 1;
}
.key {
  color: var(--muted);
  padding-left: var(--s-16);
}
.arrow {
  color: var(--muted);
}
.sep {
  height: 0;
  margin: var(--s-4) 0;
  border: 0;
  border-top: var(--hairline) solid var(--line);
}
</style>
