<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { ariaSort } from "../logic/request";
import { scrollToReveal, visibleWindow } from "../logic/virtual";
import { PAGE_SIZE, contextRow, ensureRows, frames, moveSelection, pageVersion, rowAt, selectEverything, selectRow, sortBy } from "../state";
import type { FrameRow, SortKey } from "../types";

// The table of the frames (SIDEREA-257): columns, sorts and status as the Swift `FramesTable`. Only the rows in view are drawn, and Rust
// sends them a page at a time, so 5,000 frames cost what 50 do. Click, Shift and Command/Control click select, the arrow keys move, a
// right click opens the menu of the frames.
const props = defineProps<{ mosaic: boolean }>();
const emit = defineEmits<{ menu: [x: number, y: number]; open: [url: string] }>();

const COLUMNS: { key: SortKey; label: () => string; width: string; mono?: boolean }[] = [
  { key: "name", label: () => t("File"), width: "minmax(120px, 2.2fr)" },
  { key: "status", label: () => t("Status"), width: "minmax(110px, 1.6fr)" },
  { key: "session", label: () => t("frames.column.session"), width: "minmax(70px, 1fr)" },
  { key: "captured", label: () => t("Time"), width: "minmax(44px, 1fr)", mono: true },
  { key: "group", label: () => t("Group"), width: "minmax(70px, 0.8fr)" },
  { key: "tile", label: () => t("Tile"), width: "minmax(60px, 0.8fr)" },
  { key: "filter", label: () => t("Filter"), width: "minmax(40px, 0.6fr)" },
  { key: "exposure", label: () => t("Exposure"), width: "minmax(56px, 0.7fr)", mono: true },
  { key: "gain", label: () => t("Gain"), width: "minmax(36px, 0.5fr)", mono: true },
  { key: "temperature", label: () => t("Temp."), width: "minmax(56px, 0.7fr)", mono: true },
];
const columns = computed(() => COLUMNS.filter((column) => props.mosaic || column.key !== "tile"));
const template = computed(() => columns.value.map((column) => column.width).join(" "));

const scroller = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewHeight = ref(400);
const rowHeight = ref(28);
let observer: ResizeObserver | undefined;

onMounted(() => {
  const probe = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--h-row"));
  if (probe > 0) rowHeight.value = probe;
  if (scroller.value) {
    viewHeight.value = scroller.value.clientHeight;
    observer = new ResizeObserver(() => {
      if (scroller.value) viewHeight.value = scroller.value.clientHeight;
    });
    observer.observe(scroller.value);
  }
});
onBeforeUnmount(() => observer?.disconnect());

const count = computed(() => frames.table?.count ?? 0);
const view = computed(() => visibleWindow(count.value, rowHeight.value, scrollTop.value, viewHeight.value));
const indexes = computed(() => Array.from({ length: view.value.end - view.value.start }, (_, offset) => view.value.start + offset));

watch(
  view,
  (window) => void ensureRows(window.start, window.end),
  { immediate: true },
);
watch(() => frames.table, () => void ensureRows(view.value.start, view.value.end));

function onScroll(): void {
  if (scroller.value) scrollTop.value = scroller.value.scrollTop;
}

const rows = computed(() => {
  void pageVersion.value;
  return indexes.value.map((index) => ({ index, row: rowAt(index) }));
});

const isSelected = (url: string | undefined): boolean => url !== undefined && frames.selection.urls.has(url);
const toggleKey = (event: MouseEvent | KeyboardEvent): boolean => event.metaKey || event.ctrlKey;

function onClick(index: number, event: MouseEvent): void {
  selectRow(index, { toggle: toggleKey(event), shift: event.shiftKey });
}
function onContext(index: number, event: MouseEvent): void {
  event.preventDefault();
  contextRow(index);
  emit("menu", event.clientX, event.clientY);
}

async function reveal(index: number | null): Promise<void> {
  if (index === null || !scroller.value) return;
  const next = scrollToReveal(index, rowHeight.value, scroller.value.scrollTop, scroller.value.clientHeight - rowHeight.value);
  scroller.value.scrollTop = next;
  scrollTop.value = next;
  await nextTick();
}

function onKey(event: KeyboardEvent): void {
  const extend = event.shiftKey;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    moveSelection(event.key === "ArrowDown" ? 1 : -1, extend);
    void reveal(frames.selection.focus);
  } else if (event.key === "PageDown" || event.key === "PageUp") {
    event.preventDefault();
    const page = Math.max(1, Math.floor(viewHeight.value / rowHeight.value) - 1);
    moveSelection(event.key === "PageDown" ? page : -page, extend);
    void reveal(frames.selection.focus);
  } else if (event.key === "Home" || event.key === "End") {
    event.preventDefault();
    moveSelection(event.key === "Home" ? -count.value : count.value, extend);
    void reveal(frames.selection.focus);
  } else if ((event.key === "a" || event.key === "A") && toggleKey(event)) {
    event.preventDefault();
    selectEverything();
  } else if (event.key === "Enter" && frames.selection.focus !== null) {
    const url = frames.urls[frames.selection.focus];
    if (url) emit("open", url);
  } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
    event.preventDefault();
    const box = scroller.value?.getBoundingClientRect();
    emit("menu", (box?.left ?? 0) + 40, (box?.top ?? 0) + 40);
  }
}

function announce(row: FrameRow | undefined): string {
  if (!row) return "";
  const parts = [row.fileName, row.status.text, row.session, row.groupName];
  if (row.isExcluded) parts.push(t("Excluded"));
  return parts.filter(Boolean).join(", ");
}

const STATUS_ICON: Record<string, string | null> = { ok: "check", marked: "warn", kept: "check", missing: "warn", unreadable: "warn", skipped: "warn", warning: "warn", excluded: null, pending: null };
const statusIcon = (row: FrameRow): string | null => STATUS_ICON[row.status.kind] ?? null;
const cell = (row: FrameRow, key: SortKey): string => {
  switch (key) {
    case "session": return row.session;
    case "captured": return row.timeLabel ?? "";
    case "group": return row.groupName;
    case "tile": return row.tile ?? "";
    case "filter": return row.filter ?? "";
    case "exposure": return row.exposure;
    case "gain": return row.gain;
    case "temperature": return row.temperature;
    default: return "";
  }
};
const sortMark = (key: SortKey): string => (frames.request.sort?.key === key ? (frames.request.sort.ascending ? "▲" : "▼") : "");

defineExpose({ reveal, PAGE_SIZE });
</script>

<template>
  <div class="table" role="grid" :aria-rowcount="count + 1" :aria-colcount="columns.length" :aria-label="t('Frames')" :aria-multiselectable="true">
    <div class="head" role="row" :style="{ gridTemplateColumns: template }">
      <button
        v-for="column in columns"
        :key="column.key"
        type="button"
        role="columnheader"
        class="th"
        :aria-sort="ariaSort(frames.request.sort, column.key)"
        @click="sortBy(column.key)"
      >
        <span class="label">{{ column.label() }}</span>
        <span class="mark" aria-hidden="true">{{ sortMark(column.key) }}</span>
      </button>
    </div>
    <div ref="scroller" class="scroll" tabindex="0" :aria-activedescendant="frames.selection.focus !== null ? `frame-row-${frames.selection.focus}` : undefined" @scroll.passive="onScroll" @keydown="onKey">
      <div :style="{ height: view.before + 'px' }"></div>
      <div
        v-for="item in rows"
        :id="`frame-row-${item.index}`"
        :key="item.index"
        class="tr"
        :class="{ on: isSelected(frames.urls[item.index]), dim: item.row?.dimmed, missing: item.row?.isMissing, focus: frames.selection.focus === item.index }"
        role="row"
        :aria-rowindex="item.index + 2"
        :aria-selected="isSelected(frames.urls[item.index])"
        :aria-label="announce(item.row)"
        :title="item.row?.status.help || undefined"
        :style="{ gridTemplateColumns: template, height: rowHeight + 'px' }"
        @click="onClick(item.index, $event)"
        @dblclick="item.row && emit('open', item.row.url)"
        @contextmenu="onContext(item.index, $event)"
      >
        <template v-if="item.row">
          <template v-for="column in columns" :key="column.key">
            <span v-if="column.key === 'name'" class="td name" role="gridcell" :title="item.row.url">{{ item.row.fileName }}</span>
            <span v-else-if="column.key === 'status'" class="td status" :class="item.row.status.kind" role="gridcell">
              <Icon v-if="statusIcon(item.row)" :name="statusIcon(item.row) as string" size="12px" />
              <span class="text">{{ item.row.status.text }}</span>
            </span>
            <span v-else class="td" :class="{ mono: column.mono }" role="gridcell">{{ cell(item.row, column.key) }}</span>
          </template>
        </template>
      </div>
      <div :style="{ height: view.after + 'px' }"></div>
    </div>
  </div>
</template>

<style scoped>
.table {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  background: var(--panel);
}
.head,
.tr {
  display: grid;
  align-items: center;
  column-gap: var(--s-8);
  padding: 0 var(--s-12);
}
.head {
  flex: none;
  height: var(--h-row);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
}
.th {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  min-width: 0;
  height: 100%;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--muted);
  font-size: var(--fs-s);
  text-align: left;
}
.th:hover {
  color: var(--text);
}
.mark {
  font-size: var(--fs-xs);
  color: var(--accent-ink);
}
.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  outline-offset: calc(-1 * var(--focus-w));
}
.tr {
  border-bottom: var(--hairline) solid var(--line);
  cursor: default;
  position: relative;
  user-select: none;
  -webkit-user-select: none;
}
.tr:hover {
  background: var(--raised-h);
}
.tr.on {
  background: var(--accent-soft);
}
.tr.focus.on::before {
  content: "";
  position: absolute;
  inset: 0 auto 0 0;
  width: var(--s-2);
  background: var(--accent);
}
.tr.dim {
  opacity: 0.55;
}
.tr.missing .name {
  text-decoration: line-through;
}
.td {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-s);
}
.name {
  font-size: var(--fs);
}
.status {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  color: var(--muted);
}
.status.ok {
  color: var(--muted);
}
.status.ok :deep(.icon) {
  color: var(--ok);
}
.status.marked {
  color: var(--danger);
}
.status.marked :deep(.icon),
.status.missing :deep(.icon),
.status.unreadable :deep(.icon),
.status.skipped :deep(.icon),
.status.warning :deep(.icon) {
  color: var(--warning);
}
.status.marked :deep(.icon) {
  color: var(--danger);
}
.text {
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
