<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import Icon from "../../components/Icon.vue";
import { errorText } from "../../api";
import * as api from "../api";
import { MATRIX, ORIGIN_TITLE, borderOf, cellKey, isMarked, rowHeight, scrolls, toggleMark } from "../logic/matrix";
import { edit, frames } from "../state";
import { ORIGINS, type Choice, type Matrix, type MatrixCell } from "../types";
import { isRunning, tryAsVariant } from "../../stack/state";
import FramesDialog from "./FramesDialog.vue";
import FramesMenu, { type MenuEntry } from "./FramesMenu.vue";

// "Sessions and Calibration" (SIDEREA-107, Swift `CalibrationMatrixSheet`): which flat, dark and bias each session gets. A cell opens what can be
// chosen for it; the checks on the right name what is wrong and mark the cells it is about. Every change goes through Rust as an edit of the
// project (and can be undone), and the matrix is read afresh afterwards.
const emit = defineEmits<{ close: [] }>();
const matrix = ref<Matrix | null>(null);
const mode = ref<"frames" | "masters">("frames");
const marked = ref<Set<string>>(new Set(frames.calibrationMark.map(([session, column]) => cellKey(session, column))));
const open = ref<{ cell: MatrixCell; x: number; y: number } | null>(null);
// "Try as Variant…" (SIDEREA-259): a new stack variant that takes another flat, dark or bias for this cell; the Stack step opens on it.
const menu = ref<{ x: number; y: number; entries: MenuEntry[] } | null>(null);
function cellMenu(cell: MatrixCell, excluded: boolean, event: MouseEvent): void {
  event.preventDefault();
  menu.value = {
    x: event.clientX,
    y: event.clientY,
    entries: [{ kind: "item", label: t("Try as Variant…"), disabled: isRunning() || excluded || cell.origin === "notNeeded", run: () => void tryAsVariant(cell.session, cell.column) }],
  };
}
const gridWidth = ref(800);
const grid = ref<HTMLElement | null>(null);
const popover = ref<HTMLElement | null>(null);
let observer: ResizeObserver | undefined;
let returnFocus: HTMLElement | null = null;

async function load(): Promise<void> {
  try {
    matrix.value = await api.matrix();
  } catch (error) {
    frames.message = errorText(error);
    emit("close");
  }
}
onMounted(async () => {
  await load();
  await nextTick();
  if (grid.value) {
    gridWidth.value = grid.value.clientWidth;
    observer = new ResizeObserver(() => grid.value && (gridWidth.value = grid.value.clientWidth));
    observer.observe(grid.value);
  }
});
onBeforeUnmount(() => observer?.disconnect());
watch(() => frames.snapshot.revision, () => void load());

const columns = computed(() => matrix.value?.columns ?? []);
const sideways = computed(() => scrolls(columns.value.length, gridWidth.value));
const template = computed(() => {
  const cell = sideways.value ? `${MATRIX.cellWidth}px` : `minmax(${MATRIX.cellMinWidth}px, 1fr)`;
  return `${MATRIX.sessionColumn}px ${MATRIX.lightsColumn}px repeat(${columns.value.length}, ${cell})`;
});
const swatch = (kind: string): string => `var(--frame-${kind})`;
const textOf = (cell: MatrixCell): string => (mode.value === "frames" ? cell.text : cell.mastersText);
const detailOf = (cell: MatrixCell): string => (mode.value === "frames" ? cell.detail : cell.mastersDetail);
const labelOf = (cell: MatrixCell): string => {
  const base = mode.value === "frames" ? cell.accessibilityLabel : cell.mastersAccessibilityLabel;
  return [base, ...cell.checks].filter(Boolean).join(". ");
};
const cellStyle = (cell: MatrixCell): Record<string, string> => {
  const border = borderOf(cell.origin);
  return { "--bw": `${border.width}px`, "--bs": border.dash ? "dashed" : "solid" };
};

async function apply(action: number): Promise<void> {
  const edited = await edit({ kind: "matrix", action });
  if (edited !== null || frames.message === null) await load();
}
async function choose(choice: Choice, enabled: boolean): Promise<void> {
  if (enabled) await apply(choice.action);
  refreshPopover();
}
async function reset(actions: number[]): Promise<void> {
  for (const action of actions) await edit({ kind: "matrix", action });
  await load();
  refreshPopover();
}
/** After a change the open cell is read from the new matrix, so its checks show at once. */
function refreshPopover(): void {
  const current = open.value;
  if (!current || !matrix.value) return;
  const row = matrix.value.rows.find((entry) => entry.id === current.cell.session);
  const cell = row?.cells.find((entry) => entry.column === current.cell.column);
  open.value = cell?.popover ? { ...current, cell } : null;
}
watch(matrix, refreshPopover);

function openCell(cell: MatrixCell, event: MouseEvent): void {
  if (!cell.popover) return;
  returnFocus = event.currentTarget as HTMLElement;
  const box = returnFocus.getBoundingClientRect();
  open.value = { cell, x: Math.min(box.left, window.innerWidth - 350), y: Math.min(box.bottom + 4, window.innerHeight - 420) };
  void nextTick(() => popover.value?.querySelector<HTMLElement>("button:not(:disabled)")?.focus());
}
function closePopover(): void {
  open.value = null;
  returnFocus?.focus();
}
function onClose(): void {
  if (open.value) closePopover();
  else emit("close");
}
function markCells(cells: [string, string][]): void {
  marked.value = toggleMark(marked.value, cells);
}
function manage(): void {
  const first = matrix.value?.rows[0]?.id ?? null;
  emit("close");
  frames.sessionsOpen = { selected: first };
}
</script>

<template>
  <FramesDialog :title="t('Sessions and Calibration')" width="min(1100px, 96%)" @close="onClose">
    <p class="fr-muted lead">{{ t("Which session gets which flat, dark and bias. Click a cell to assign frames or a master.") }}</p>
    <div class="modes seg" role="group" :aria-label="t('Sessions and Calibration')">
      <button type="button" :class="{ on: mode === 'frames' }" :aria-pressed="mode === 'frames'" @click="mode = 'frames'">{{ t("Frames") }}</button>
      <button type="button" :class="{ on: mode === 'masters' }" :aria-pressed="mode === 'masters'" @click="mode = 'masters'">{{ t("calibration.mode.masters") }}</button>
    </div>

    <div v-if="matrix?.isEmpty" class="empty">
      <h3>{{ t("No lights in the project") }}</h3>
      <p class="fr-muted">{{ t("Sessions are made from the lights. Add lights in the Frames step.") }}</p>
    </div>
    <div v-else-if="matrix" class="body">
      <div ref="grid" class="grid-wrap" :class="{ sideways }">
        <div class="grid" :style="{ gridTemplateColumns: template }" role="table" :aria-label="t('Sessions and Calibration')">
          <div class="h sticky" role="columnheader">{{ t("calibration.column.session") }}</div>
          <div class="h sticky2" role="columnheader">{{ t("Lights") }}</div>
          <div v-for="column in columns" :key="column.id" class="h" role="columnheader">
            <span class="swatch" :style="{ background: swatch(column.kind) }"></span>{{ column.title }}
          </div>
          <template v-for="row in matrix.rows" :key="row.id">
            <div class="session sticky" :class="{ excluded: row.isExcluded }" role="rowheader" :style="{ minHeight: rowHeight(row.lights.length) + 'px' }">
              <strong>{{ row.title }}</strong>
              <span v-if="row.subtitle" class="fr-muted small">{{ row.subtitle }}</span>
              <span v-if="row.isExcluded" class="fr-muted small">{{ t("Excluded") }}</span>
            </div>
            <ul class="lights sticky2 small fr-muted" role="cell">
              <li v-for="line in row.lights" :key="line">{{ line }}</li>
            </ul>
            <template v-for="cell in row.cells" :key="cell.column">
              <component
                :is="cell.popover ? 'button' : 'div'"
                class="cell"
                :class="[`o-${cell.origin}`, { marked: marked.has(cellKey(cell.session, cell.column)) }]"
                :style="cellStyle(cell)"
                :type="cell.popover ? 'button' : undefined"
                role="cell"
                :aria-label="labelOf(cell)"
                @click="openCell(cell, $event)"
                @contextmenu="cellMenu(cell, row.isExcluded, $event)"
              >
                <Icon v-if="cell.warns" name="warn" size="12px" class="warn" />
                <span class="text">{{ textOf(cell) }}</span>
                <span v-if="detailOf(cell)" class="detail fr-muted small">{{ detailOf(cell) }}</span>
              </component>
            </template>
          </template>
        </div>
        <ul class="legend" :aria-label="t('Sessions and Calibration')">
          <li v-for="origin in ORIGINS" :key="origin"><span class="key" :class="`o-${origin}`"></span>{{ t(ORIGIN_TITLE[origin]) }}</li>
        </ul>
      </div>

      <aside class="checks" :aria-label="t('Checks')">
        <h3>{{ t("Checks") }}</h3>
        <p v-if="matrix.checks.length === 0" class="ok"><Icon name="check" />{{ t("All good") }}</p>
        <button
          v-for="(check, index) in matrix.checks"
          :key="index"
          type="button"
          class="check"
          :class="[check.severity, { on: isMarked(marked, check.cells) }]"
          :aria-pressed="isMarked(marked, check.cells)"
          @click="markCells(check.cells)"
        >
          <Icon :name="check.severity === 'warning' ? 'warn' : 'info'" />
          <span>{{ check.message }}</span>
        </button>
        <h3>{{ t("Result") }}</h3>
        <p class="fr-muted result">{{ matrix.result }}</p>
      </aside>
    </div>

    <footer>
      <button type="button" class="btn" @click="manage()"><Icon name="sliders" />{{ t("Manage Sessions…") }}</button>
      <span class="grow"></span>
      <button type="button" class="btn primary" @click="emit('close')">{{ t("Done") }}</button>
    </footer>

    <FramesMenu v-if="menu" :x="menu.x" :y="menu.y" :entries="menu.entries" :label="t('Calibration')" @close="menu = null" />
    <div v-if="open?.cell.popover" ref="popover" class="popover" role="dialog" :aria-label="open.cell.popover.title" :style="{ left: open.x + 'px', top: open.y + 'px' }">
      <h4>{{ open.cell.popover.title }}</h4>
      <template v-if="open.cell.popover.frames.length">
        <p class="tag">{{ t("Frames") }}</p>
        <button v-for="choice in open.cell.popover.frames" :key="choice.action" type="button" class="choice" :disabled="!open.cell.popover.assignsFrames" @click="choose(choice, open.cell.popover.assignsFrames)">
          <span class="tick"><Icon v-if="choice.isOn || (choice.isUsed && !open.cell.popover.assignsFrames)" name="check" size="11px" /></span>
          <span class="lines"><span>{{ choice.title }}</span><span v-if="choice.detail || (choice.isUsed && !choice.isOn && open.cell.popover.assignsFrames)" class="fr-muted small">{{ [choice.detail, choice.isUsed && !choice.isOn && open.cell.popover.assignsFrames ? t("In use") : ""].filter(Boolean).join(" · ") }}</span></span>
        </button>
      </template>
      <template v-if="open.cell.popover.masters.length || open.cell.popover.buildFromFrames">
        <p class="tag">{{ t("Finished masters") }}</p>
        <button v-for="choice in [...open.cell.popover.masters, ...(open.cell.popover.buildFromFrames ? [open.cell.popover.buildFromFrames] : [])]" :key="choice.action" type="button" class="choice" :disabled="open.cell.popover.isReadOnly" @click="choose(choice, !open.cell.popover.isReadOnly)">
          <span class="tick"><Icon v-if="choice.isOn" name="check" size="11px" /></span>
          <span class="lines"><span>{{ choice.title }}</span><span v-if="choice.detail" class="fr-muted small">{{ choice.detail }}</span></span>
        </button>
      </template>
      <hr />
      <button v-if="open.cell.popover.withoutFlat" type="button" class="choice" :disabled="open.cell.popover.isReadOnly" @click="apply(open.cell.popover.withoutFlat[1])">
        <span class="tick"><Icon v-if="open.cell.popover.withoutFlat[0]" name="check" size="11px" /></span>
        <span class="lines"><span>{{ t("calibration.popover.stackWithoutFlat") }}</span></span>
      </button>
      <p v-if="open.cell.popover.note" class="fr-muted small note">{{ open.cell.popover.note }}</p>
      <button type="button" class="fr-btn-ghost" :disabled="open.cell.popover.reset.length === 0" @click="reset(open.cell.popover.reset)">{{ t("Reset (All Sessions)") }}</button>
    </div>
  </FramesDialog>
</template>

<style scoped>
.lead {
  margin: 0;
}
.modes {
  align-self: flex-start;
}
.small {
  font-size: var(--fs-s);
}
.empty {
  padding: var(--s-24);
  text-align: center;
}
.body {
  display: flex;
  gap: var(--s-16);
  min-height: 0;
  overflow: hidden;
}
.grid-wrap {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  overflow: auto;
}
.grid {
  display: grid;
  gap: var(--s-4);
  align-content: start;
  width: max-content;
  min-width: 100%;
}
.h {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  padding: var(--s-4) var(--s-8);
  font-size: var(--fs-s);
  color: var(--muted);
  font-weight: var(--fw-strong);
}
.swatch {
  width: 10px;
  height: 10px;
  border-radius: 2px; /* carbon-ok: 10px colour swatch, meant to be nearly square */
}
.sticky {
  position: sticky;
  left: 0;
  z-index: 2;
  background: var(--panel);
}
.sticky2 {
  position: sticky;
  left: 150px;
  z-index: 2;
  background: var(--panel);
}
.session {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  padding: var(--s-8);
}
.session.excluded {
  opacity: 0.55;
}
.lights {
  margin: 0;
  padding: var(--s-8);
  list-style: none;
}
.cell {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--s-2);
  padding: var(--s-8);
  text-align: left;
  color: var(--text);
  background: var(--raised);
  border: var(--bw, var(--hairline)) var(--bs, solid) var(--line);
  border-radius: var(--r);
}
button.cell:hover {
  background: var(--raised-h);
}
.cell.o-own,
.key.o-own {
  background: var(--accent-soft);
  border-color: var(--accent);
}
.cell.o-shared,
.key.o-shared {
  background: color-mix(in srgb, var(--frame-flat) 12%, transparent);
}
.cell.o-allSessions,
.key.o-allSessions {
  background: var(--raised);
}
.cell.o-missing,
.key.o-missing {
  background: color-mix(in srgb, var(--danger) 10%, transparent);
  border-color: var(--line-strong);
}
.cell.o-noneInProject,
.key.o-noneInProject {
  background: var(--bg);
}
.cell.o-withoutFlat,
.key.o-withoutFlat {
  background: var(--bg);
  border-color: var(--muted);
}
.cell.o-notNeeded,
.key.o-notNeeded {
  background: var(--canvas);
  opacity: 0.5;
}
.cell.marked {
  outline: var(--focus-w) solid var(--accent);
  outline-offset: 1px;
}
.warn {
  position: absolute;
  top: var(--s-6);
  right: var(--s-6);
  color: var(--warning);
}
.text {
  font-size: var(--fs);
}
.legend {
  display: flex;
  flex-wrap: wrap;
  gap: var(--s-12);
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: var(--fs-s);
  color: var(--muted);
}
.legend li {
  display: flex;
  align-items: center;
  gap: var(--s-6);
}
.key {
  width: 14px;
  height: 14px;
  border: 1px solid var(--line-strong);
  border-radius: var(--r);
}
.checks {
  width: 280px;
  flex: none;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
}
.checks h3 {
  margin: var(--s-4) 0 0;
  font-size: var(--fs-s);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.ok {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  margin: 0;
  color: var(--ok);
}
.check {
  display: flex;
  gap: var(--s-8);
  align-items: flex-start;
  padding: var(--s-8);
  text-align: left;
  color: var(--text);
  background: var(--raised);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
.check.warning :deep(.icon) {
  color: var(--warning);
}
.check.on {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.result {
  margin: 0;
  line-height: var(--lh-text);
}
footer {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
footer .btn {
  display: flex;
  align-items: center;
  gap: var(--s-6);
}
.grow {
  flex: 1;
}
.popover {
  position: fixed;
  z-index: 40;
  width: 330px;
  max-height: 80vh;
  overflow-y: auto;
  padding: var(--s-12);
  background: var(--panel);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
}
.popover h4 {
  margin: 0 0 var(--s-6);
}
.tag {
  margin: var(--s-8) 0 var(--s-2);
  font-size: var(--fs-xs);
  color: var(--muted);
  text-transform: uppercase;
}
.choice {
  display: flex;
  gap: var(--s-8);
  width: 100%;
  padding: var(--s-4) 0;
  border: 0;
  background: transparent;
  color: var(--text);
  text-align: left;
  align-items: flex-start;
}
.choice:hover:not(:disabled) {
  background: var(--raised-h);
}
.tick {
  width: 14px;
  flex: none;
  color: var(--accent-ink);
  display: flex;
  justify-content: center;
  padding-top: var(--s-2);
}
.lines {
  display: flex;
  flex-direction: column;
}
hr {
  border: 0;
  border-top: var(--hairline) solid var(--line);
  margin: var(--s-8) 0;
}
.note {
  margin: var(--s-4) 0;
}
</style>
