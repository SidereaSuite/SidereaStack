<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { scrollToReveal, visibleWindow } from "../../frames/logic/virtual";
import { state as app } from "../../state";
import { transportAction } from "../logic/transport";
import { analyze, contextRow, moveSelection, runTransport, selectEverything, selectRow, sortBy } from "../state";
import type { Row, SortKey } from "../types";
import Thumbnail from "./Thumbnail.vue";

// The table of the lights with what the analysis measured (Swift `AnalyzeTable`): a thumbnail, the file with a badge on the reference, the
// status and the numbers. A number that stands out is red and bold, unless its frame is left out. Only the rows in view are drawn.
const emit = defineEmits<{ menu: [x: number, y: number]; open: [url: string] }>();

interface Column {
  key: SortKey | "thumb";
  label: () => string;
  /** The narrowest and the ideal width in pixels at 100 % text size (Swift `AnalyzeTable`: `.width(min:ideal:)`). */
  min: number;
  ideal: number;
  numeric?: boolean;
  /** Takes the space that is left. */
  grows?: boolean;
}
const COLUMNS: Column[] = [
  { key: "thumb", label: () => "", min: 64, ideal: 64 },
  { key: "name", label: () => t("File"), min: 120, ideal: 180, grows: true },
  { key: "status", label: () => t("Status"), min: 130, ideal: 220 },
  { key: "session", label: () => t("frames.column.session"), min: 70, ideal: 100 },
  { key: "filter", label: () => t("Filter"), min: 40, ideal: 60 },
  { key: "stars", label: () => t("Stars"), min: 40, ideal: 56, numeric: true },
  { key: "fwhm", label: () => t("FWHM (px)"), min: 56, ideal: 70, numeric: true },
  { key: "roundness", label: () => t("Roundness"), min: 60, ideal: 76, numeric: true },
  { key: "signal", label: () => t("Signal (% of median)"), min: 70, ideal: 130, numeric: true },
  { key: "background", label: () => t("Background"), min: 64, ideal: 76, numeric: true },
  { key: "score", label: () => t("Score"), min: 40, ideal: 76, numeric: true },
  { key: "alignedStars", label: () => t("Stars (aligned)"), min: 40, ideal: 90, numeric: true },
];
// The columns lie between their narrowest and their ideal width and the table scrolls sideways below the sum of the narrowest ones. The
// widths follow the Text Size setting like the text does.
const factor = computed(() => app.textSize / 100);
const template = computed(() =>
  COLUMNS.map((column) => (column.grows ? `minmax(${column.min * factor.value}px, 1fr)` : `minmax(${column.min * factor.value}px, ${column.ideal * factor.value}px)`)).join(" "),
);
const narrowest = computed(() => COLUMNS.reduce((sum, column) => sum + column.min, 0) * factor.value + (COLUMNS.length - 1) * 8 + 24);

const scroller = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewHeight = ref(300);
const rowHeight = ref(46);
let observer: ResizeObserver | undefined;
onMounted(() => {
  if (scroller.value) {
    viewHeight.value = scroller.value.clientHeight;
    observer = new ResizeObserver(() => {
      if (scroller.value) viewHeight.value = scroller.value.clientHeight;
    });
    observer.observe(scroller.value);
  }
});
onBeforeUnmount(() => observer?.disconnect());

const count = computed(() => analyze.rows.length);
const view = computed(() => visibleWindow(count.value, rowHeight.value, scrollTop.value, viewHeight.value));
const visible = computed(() => analyze.rows.slice(view.value.start, view.value.end).map((row, offset) => ({ index: view.value.start + offset, row })));
const onScroll = (): void => {
  if (scroller.value) scrollTop.value = scroller.value.scrollTop;
};

const isSelected = (url: string): boolean => analyze.selection.urls.has(url);
const toggleKey = (event: MouseEvent | KeyboardEvent): boolean => event.metaKey || event.ctrlKey;

function onContext(index: number, event: MouseEvent): void {
  event.preventDefault();
  contextRow(index);
  emit("menu", event.clientX, event.clientY);
}

async function reveal(index: number | null): Promise<void> {
  if (index === null || !scroller.value) return;
  const next = scrollToReveal(index, rowHeight.value, scroller.value.scrollTop, scroller.value.clientHeight);
  scroller.value.scrollTop = next;
  scrollTop.value = next;
  await nextTick();
}
watch(() => analyze.selection.focus, (focus) => void reveal(focus));

function onKey(event: KeyboardEvent): void {
  // ← → step through the frames, Space plays and pauses, X excludes the shown frame (the keys of the transport).
  const action = transportAction(event);
  if (action) {
    event.preventDefault();
    runTransport(action);
    return;
  }
  const extend = event.shiftKey;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    moveSelection(event.key === "ArrowDown" ? 1 : -1, extend);
  } else if (event.key === "PageDown" || event.key === "PageUp") {
    event.preventDefault();
    const page = Math.max(1, Math.floor(viewHeight.value / rowHeight.value) - 1);
    moveSelection(event.key === "PageDown" ? page : -page, extend);
  } else if (event.key === "Home" || event.key === "End") {
    event.preventDefault();
    moveSelection(event.key === "Home" ? -count.value : count.value, extend);
  } else if ((event.key === "a" || event.key === "A") && toggleKey(event)) {
    event.preventDefault();
    selectEverything();
  } else if (event.key === "Enter" && analyze.selection.focus !== null) {
    const url = analyze.urls[analyze.selection.focus];
    if (url) emit("open", url);
  } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
    event.preventDefault();
    const box = scroller.value?.getBoundingClientRect();
    emit("menu", (box?.left ?? 0) + 40, (box?.top ?? 0) + 40);
  }
}

const NUMBERS: Record<string, (row: Row) => string> = {
  stars: (row) => row.stars, fwhm: (row) => row.fwhm, roundness: (row) => row.roundness, signal: (row) => row.signal,
  background: (row) => row.background, score: (row) => row.score, alignedStars: (row) => row.alignedStars,
};
const DEVIATES: Partial<Record<SortKey, keyof Row["deviates"]>> = { stars: "stars", fwhm: "fwhm", roundness: "roundness", signal: "signal", background: "background" };
const deviates = (row: Row, key: SortKey): boolean => !row.isExcluded && DEVIATES[key] !== undefined && row.deviates[DEVIATES[key] as keyof Row["deviates"]];

function announce(row: Row): string {
  const parts = [row.fileName, row.status.text];
  if (row.reference) parts.push(t("Reference"));
  if (row.isExcluded) parts.push(t("Excluded"));
  return parts.join(", ");
}
const ariaSort = (key: SortKey | "thumb"): "ascending" | "descending" | "none" =>
  analyze.request.sort?.key !== key ? "none" : analyze.request.sort.ascending ? "ascending" : "descending";
const sortMark = (key: SortKey | "thumb"): string => (analyze.request.sort?.key === key ? (analyze.request.sort.ascending ? "▲" : "▼") : "");
const STATUS_ICON: Record<string, string | null> = { ok: "check", marked: "warn", kept: "check", missing: "warn", unreadable: "warn", skipped: "warn", warning: "warn" };
</script>

<template>
  <div class="table" role="grid" :aria-rowcount="count + 1" :aria-colcount="COLUMNS.length" :aria-label="t('Lights')" :aria-multiselectable="true">
    <div class="inner" :style="{ minWidth: narrowest + 'px' }">
    <div class="head" role="row" :style="{ gridTemplateColumns: template }">
      <template v-for="column in COLUMNS" :key="column.key">
        <span v-if="column.key === 'thumb'" role="columnheader" class="th" aria-hidden="true"></span>
        <button v-else type="button" role="columnheader" class="th" :class="{ numeric: column.numeric }" :aria-sort="ariaSort(column.key)" @click="sortBy(column.key)" :title="column.label()">
          <span class="label">{{ column.label() }}</span>
          <span class="mark" aria-hidden="true">{{ sortMark(column.key) }}</span>
        </button>
      </template>
    </div>
    <div ref="scroller" class="scroll" tabindex="0" :aria-activedescendant="analyze.selection.focus !== null ? `analyze-row-${analyze.selection.focus}` : undefined" @scroll.passive="onScroll" @keydown="onKey">
      <div :style="{ height: view.before + 'px' }"></div>
      <div
        v-for="item in visible"
        :id="`analyze-row-${item.index}`"
        :key="item.row.url"
        class="tr"
        :class="{ on: isSelected(item.row.url), dim: item.row.dimmed, missing: item.row.isMissing, focus: analyze.selection.focus === item.index }"
        role="row"
        :aria-rowindex="item.index + 2"
        :aria-selected="isSelected(item.row.url)"
        :aria-label="announce(item.row)"
        :title="item.row.status.help || undefined"
        :style="{ gridTemplateColumns: template, height: rowHeight + 'px' }"
        @click="selectRow(item.index, { toggle: toggleKey($event), shift: $event.shiftKey })"
        @dblclick="emit('open', item.row.url)"
        @contextmenu="onContext(item.index, $event)"
      >
        <span class="td" role="gridcell"><Thumbnail :url="item.row.url" /></span>
        <span class="td name" role="gridcell" :title="item.row.url">
          <span class="file">{{ item.row.fileName }}</span>
          <span v-if="item.row.reference" class="badge" :class="item.row.reference">{{ t("Reference") }}</span>
        </span>
        <span class="td status" :class="item.row.status.kind" role="gridcell">
          <Icon v-if="STATUS_ICON[item.row.status.kind]" :name="STATUS_ICON[item.row.status.kind] as string" size="12px" />
          <span class="text">{{ item.row.status.text }}</span>
        </span>
        <span class="td" role="gridcell">{{ item.row.session }}</span>
        <span class="td" role="gridcell">{{ item.row.filter ?? "" }}</span>
        <span v-for="key in (['stars', 'fwhm', 'roundness', 'signal', 'background', 'score', 'alignedStars'] as SortKey[])" :key="key" class="td num" :class="{ bad: deviates(item.row, key) }" role="gridcell">
          {{ NUMBERS[key](item.row) }}
        </span>
      </div>
      <div :style="{ height: view.after + 'px' }"></div>
    </div>
    </div>
  </div>
</template>

<style scoped>
.table {
  min-height: 0;
  height: 100%;
  overflow-x: auto;
  overflow-y: hidden;
  background: var(--panel);
}
.inner {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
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
  min-height: var(--h-row);
  background: var(--chrome);
  border-bottom: var(--hairline) solid var(--line);
}
.th {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  min-width: 0;
  padding: var(--s-4) 0;
  border: 0;
  background: transparent;
  color: var(--muted);
  font-size: var(--fs-s);
  text-align: left;
}
.th.numeric {
  justify-content: flex-end;
}
.th:hover {
  color: var(--text);
}
.label {
  min-width: 0;
  /* Wraps at spaces; a word that still does not fit is cut off (the tooltip has the full text). */
  overflow: hidden;
  text-overflow: ellipsis;
  line-height: 1.15;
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
.tr.missing .file {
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
  display: flex;
  align-items: center;
  gap: var(--s-6);
  font-size: var(--fs);
}
.file {
  overflow: hidden;
  text-overflow: ellipsis;
}
.badge {
  flex: none;
  padding: 0 var(--s-6);
  border-radius: var(--r);
  font-size: var(--fs-xs);
  border: var(--hairline) solid var(--accent);
  color: var(--accent-ink);
}
.badge.manual {
  background: var(--accent-soft);
}
.num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.num.bad {
  color: var(--danger);
  font-weight: var(--fw-strong);
}
.status {
  display: flex;
  align-items: center;
  gap: var(--s-4);
  color: var(--muted);
}
.status.ok :deep(.icon) {
  color: var(--ok);
}
.status.marked {
  color: var(--danger);
}
.status.marked :deep(.icon) {
  color: var(--danger);
}
.status.missing :deep(.icon),
.status.unreadable :deep(.icon),
.status.skipped :deep(.icon),
.status.warning :deep(.icon) {
  color: var(--warning);
}
.text {
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
