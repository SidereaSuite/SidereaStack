<script setup lang="ts">
import { computed, ref } from "vue";
import { EDGE_CURSOR, resizedFrame, windowTitle, type CanvasWindowDto, type Edge } from "../logic/canvas";
import { t } from "../i18n";
import { formatZoom } from "../logic/format";
import {
  activateWindow, closeWindow, dragWindowTo, minimizeWindow, nudgeWindow, setAutoStretch, setWindowFrame, state, toggleMaximize, toggleRollUp,
} from "../state";
import { stack } from "../stack/state";
import CompareStrip from "./CompareStrip.vue";
import Icon from "./Icon.vue";
import ImageView from "./ImageView.vue";

// One image window on the surface: a 32 pt title bar (close, minimize, roll up, maximize in one group, "name · Fit · n %" in the middle), the
// compare strip while the window is compared with others, and the image area. Position, size and state come from Rust (`CanvasLayout`); this
// only draws them and turns the pointer into the frames it asks for. The edges and corners are 8 pt strips that resize.
const props = defineProps<{ window: CanvasWindowDto; stacking: number }>();

const win = computed(() => state.windows[props.window.id]);
const active = computed(() => state.activeId === props.window.id);
const limits = computed(() => state.canvas.limits);
const isVariantResult = computed(() => !!stack.tags[state.windows[props.window.id]?.doc.path ?? ""]);
const inGroup = computed(() => state.groups.some((group) => group.windows.includes(props.window.id)));
const rolledUp = computed(() => props.window.state === "rolledUp");
const maximized = computed(() => props.window.state === "maximized");

/** The image the window shows now: its own, or the one the blink brings into it. */
const shownDoc = computed(() => {
  const blink = state.blink && state.blinkLead === props.window.id ? state.windows[state.blink.current] : undefined;
  return (blink ?? win.value)?.doc;
});
const title = computed(() => (win.value && shownDoc.value ? windowTitle(shownDoc.value.name, win.value.fitted, formatZoom(win.value.view.scale)) : ""));

const frameStyle = computed(() => {
  const display = props.window.display;
  return {
    left: `${display.x}px`,
    top: `${display.y}px`,
    width: `${display.width}px`,
    height: `${display.height}px`,
    zIndex: props.stacking + 1,
  };
});

// ---- moving and resizing ------------------------------------------------------------------------------------------------

let drag: { pointer: number; x: number; y: number; frame: CanvasWindowDto["frame"]; edge: Edge | null } | null = null;
const moving = ref(false);

function begin(event: PointerEvent, edge: Edge | null): void {
  if (event.button !== 0 || maximized.value) return;
  if (edge && rolledUp.value) return;
  void activateWindow(props.window.id);
  drag = { pointer: event.pointerId, x: event.clientX, y: event.clientY, frame: { ...props.window.frame }, edge };
  moving.value = true;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  event.preventDefault();
}

function onMove(event: PointerEvent): void {
  if (!drag || drag.pointer !== event.pointerId) return;
  const dx = event.clientX - drag.x;
  const dy = event.clientY - drag.y;
  if (drag.edge) {
    setWindowFrame(props.window.id, resizedFrame(drag.frame, drag.edge, dx, dy, { w: limits.value.minimumWidth, h: limits.value.minimumHeight }));
  } else {
    dragWindowTo(props.window.id, drag.frame.x + dx, drag.frame.y + dy);
  }
}

function end(event: PointerEvent): void {
  if (!drag || drag.pointer !== event.pointerId) return;
  drag = null;
  moving.value = false;
  const target = event.currentTarget as HTMLElement;
  if (target.hasPointerCapture(event.pointerId)) target.releasePointerCapture(event.pointerId);
}

const EDGES: Edge[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

/** The arrow keys on the title bar move the window by 10 points, with Shift they make it larger or smaller. */
function onKey(event: KeyboardEvent): void {
  const step = event.altKey ? 1 : 10;
  const delta: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
  const d = delta[event.key];
  if (!d) return;
  event.preventDefault();
  void nudgeWindow(props.window.id, d[0], d[1], event.shiftKey);
}
</script>

<template>
  <section
    class="window"
    :class="{ active, moving, maximized, rolledUp }"
    :style="frameStyle"
    :aria-label="shownDoc?.name ?? t('Image window')"
    @pointerdown.capture="activateWindow(props.window.id)"
  >
    <header
      class="bar"
      tabindex="0"
      :aria-label="t('%@. Arrow keys move the window, Shift with them resizes it.', title)"
      @pointerdown="begin($event, null)"
      @pointermove="onMove"
      @pointerup="end"
      @pointercancel="end"
      @dblclick.self="toggleRollUp(props.window.id)"
      @keydown="onKey"
    >
      <div class="buttons" role="group" :aria-label="t('Window')" @pointerdown.stop>
        <button class="wbtn close" :title="t('Close')" :aria-label="t('Close')" @click="closeWindow(props.window.id)"><Icon name="x" /></button>
        <button class="wbtn" :title="t('Minimize')" :aria-label="t('Minimize')" @click="minimizeWindow(props.window.id)"><Icon name="minimize" /></button>
        <button class="wbtn" :title="rolledUp ? t('Roll Down') : t('Roll Up')" :aria-label="rolledUp ? t('Roll Down') : t('Roll Up')" @click="toggleRollUp(props.window.id)"><Icon name="rollup" /></button>
        <button class="wbtn" :title="maximized ? t('Restore Size') : t('Maximize')" :aria-label="maximized ? t('Restore Size') : t('Maximize')" @click="toggleMaximize(props.window.id)"><Icon name="maximize" /></button>
      </div>
      <span class="title" :title="title" @dblclick="toggleRollUp(props.window.id)">{{ title }}</span>
      <span class="balance">
        <button
          v-if="win"
          class="pill"
          :class="{ on: win.doc.autoStretch }"
          :title="win.doc.autoStretch ? t('Auto-Stretch is on – click to turn it off') : t('Auto-Stretch is off – click to turn it on')"
          :aria-label="t('Auto-Stretch')"
          :aria-pressed="win.doc.autoStretch"
          @pointerdown.stop
          @click="setAutoStretch(props.window.id, !win.doc.autoStretch)"
        >
          <Icon name="stretch" />
          <span>{{ t("Auto") }}</span>
        </button>
      </span>
    </header>

    <template v-if="!rolledUp">
      <CompareStrip v-if="inGroup || isVariantResult" :window-id="props.window.id" :active="active" />
      <ImageView class="content" :window-id="props.window.id" />
      <template v-if="!maximized">
        <div
          v-for="edge in EDGES"
          :key="edge"
          class="edge"
          :class="edge"
          :style="{ cursor: EDGE_CURSOR[edge] }"
          @pointerdown="begin($event, edge)"
          @pointermove="onMove"
          @pointerup="end"
          @pointercancel="end"
        ></div>
      </template>
    </template>
  </section>
</template>

<style scoped>
.window {
  position: absolute;
  display: flex;
  flex-direction: column;
  min-width: 0;
  background: var(--canvas);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
  overflow: hidden;
}
.window.active {
  border-color: var(--accent);
}
.window.maximized {
  border-radius: 0;
}
.bar {
  flex: none;
  height: 32px;
  display: flex;
  align-items: center;
  gap: var(--s-6);
  padding: 0 var(--s-8);
  background: var(--chrome);
  color: var(--muted);
  touch-action: none;
}
.window.active .bar {
  background: linear-gradient(var(--accent-soft), var(--accent-soft)), var(--chrome);
  color: var(--text);
}
.window.moving .bar {
  cursor: grabbing;
}
.buttons {
  flex: none;
  display: flex;
  background: var(--field);
  border: var(--hairline) solid color-mix(in srgb, var(--muted) 60%, transparent);
  border-radius: var(--r-l);
  overflow: hidden;
}
.wbtn {
  width: 26px;
  height: 24px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--icon);
}
.window:not(.active) .wbtn {
  color: var(--muted);
}
.wbtn:hover {
  background: color-mix(in srgb, var(--text) 8%, transparent);
}
.wbtn.close:hover {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 22%, transparent);
}
.title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: center;
  font-size: var(--fs);
}
/* The title is centred on the window's axis, not between the buttons: a box as wide as the buttons sits on the right, with the "Auto" pill in it. */
.balance {
  flex: none;
  display: flex;
  justify-content: flex-end;
  width: calc(26px * 4 + var(--s-2));
}
/* Display-only auto-stretch of this window: filled with the accent while on (dimmed in a window that is not active), only outlined while off. */
.pill {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  height: var(--h-field);
  padding: 0 var(--s-8);
  border: var(--hairline) solid color-mix(in srgb, var(--muted) 60%, transparent);
  border-radius: var(--r-pill);
  background: transparent;
  color: var(--muted);
  font-size: var(--fs-xs);
  font-weight: 600;
}
.window.active .pill {
  color: var(--text);
}
.pill.on {
  background: color-mix(in srgb, var(--accent) 55%, var(--chrome));
  border-color: transparent;
  color: var(--on-accent);
}
.window.active .pill.on {
  background: var(--accent);
}
.content {
  flex: 1;
  min-height: 0;
}
.edge {
  position: absolute;
  touch-action: none;
}
.edge.n,
.edge.s {
  left: 8px;
  right: 8px;
  height: 8px;
}
.edge.e,
.edge.w {
  top: 8px;
  bottom: 8px;
  width: 8px;
}
.edge.n {
  top: 0;
}
.edge.s {
  bottom: 0;
}
.edge.e {
  right: 0;
}
.edge.w {
  left: 0;
}
.edge.ne,
.edge.nw,
.edge.se,
.edge.sw {
  width: 8px;
  height: 8px;
}
.edge.ne {
  top: 0;
  right: 0;
}
.edge.nw {
  top: 0;
  left: 0;
}
.edge.se {
  bottom: 0;
  right: 0;
}
.edge.sw {
  bottom: 0;
  left: 0;
}
</style>
