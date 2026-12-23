<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import Icon from "../../components/Icon.vue";
import FramesMenu, { type MenuEntry } from "../../frames/components/FramesMenu.vue";
import { t } from "../../i18n";
import { errorText } from "../../api";
import * as api from "../api";
import { ANCHORS, type Anchor, type Block, type Color, type Overlay, type TextContent } from "../types";
import { BORDER_RANGE, LOGO_SIZE_RANGE, MARGIN_RANGE, SIZE_RANGE, SPACING_RANGE, addBlock, canMove, colorFromHex, colorHex, hasBorder, insertAt, isText, moveBlock, newText, removeBlock, replaceBlock, withBorder, withPlacement, withText } from "../logic/overlay";
import { exportStep, presetAction, setOverlay, setOverlayEnabled } from "../state";

// The overlay editor (Swift `ExportOverlaySection` and `OverlayBlockEditors`): the switch, the preset it started from, the list of blocks in
// draw order, the editor of the selected block, the border. The overlay is burned into the exported picture only, never into the project's
// result. Rust keeps it (and the pictures of the logos); every change here goes there and the preview follows.
const answer = computed(() => exportStep.overlay);
const overlay = computed<Overlay>(() => answer.value?.overlay ?? { version: 1, blocks: [] });
const selectedId = computed({
  get: () => exportStep.selectedBlock,
  set: (id: string | null) => {
    exportStep.selectedBlock = id;
  },
});
const selected = computed(() => overlay.value.blocks.find((block) => block.id === selectedId.value) ?? null);
const actions = ref<{ x: number; y: number } | null>(null);
function openActions(event: MouseEvent): void {
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
  actions.value = { x: box.left, y: box.bottom };
}
const actionEntries = computed<MenuEntry[]>(() => {
  const preset = chosen.value;
  const user = preset !== null && !preset.isBundled;
  return [
    { kind: "item", label: t("Save as Preset…"), run: () => startNaming("save") },
    { kind: "item", label: t("Rename…"), disabled: !user, run: () => startNaming("rename") },
    { kind: "item", label: t("Duplicate"), disabled: preset === null, run: () => preset && void presetAction({ action: "duplicate", id: preset.id }) },
    { kind: "item", label: t("Delete…"), disabled: !user, danger: true, run: () => (deleting.value = true) },
    { kind: "separator" },
    { kind: "item", label: t("Import…"), run: () => void importPreset() },
    { kind: "item", label: t("Export…"), disabled: preset === null, run: () => void exportPreset() },
  ];
});
const naming = ref<"save" | "rename" | null>(null);
const presetName = ref("");
const deleting = ref(false);
const area = ref<HTMLTextAreaElement | null>(null);
const problem = ref<string | null>(null);
const cancelDelete = ref<HTMLButtonElement | null>(null);
watch(deleting, async (open) => {
  if (!open) return;
  await nextTick();
  cancelDelete.value?.focus();
});

watch(() => overlay.value.blocks.length, () => {
  if (selectedId.value && !selected.value) selectedId.value = null;
});

const ANCHOR_NAMES: Record<Anchor, () => string> = {
  topLeading: () => t("Top Left"),
  top: () => t("Top"),
  topTrailing: () => t("Top Right"),
  leading: () => t("Left"),
  center: () => t("Center"),
  trailing: () => t("Right"),
  bottomLeading: () => t("Bottom Left"),
  bottom: () => t("Bottom"),
  bottomTrailing: () => t("Bottom Right"),
};

const change = (next: Overlay): Promise<void> => setOverlay(next);
const edit = (block: Block): Promise<void> => change(replaceBlock(overlay.value, block));
const textOf = (block: Block): TextContent | null => (isText(block) ? block.content.text._0 : null);
const logoOf = (block: Block): { aspectRatio: number; opacity: number; tint?: Color; imageBytes?: number } | null => ("logo" in block.content ? block.content.logo._0 : null);

function blockTitle(block: Block): string {
  const text = textOf(block);
  if (text) return text.text.split("\n")[0] || t("Text Block");
  return t("Logo Block");
}

function addText(): void {
  const block = newText("{Objekt}");
  selectedId.value = block.id;
  void change(addBlock(overlay.value, block));
}
async function addLogo(): Promise<void> {
  const file = await open({ title: t("Add Logo…"), directory: false, multiple: false, filters: [{ name: t("Picture"), extensions: ["png", "jpg", "jpeg", "tif", "tiff"] }] });
  if (typeof file !== "string") return;
  try {
    const block = await api.logoBlock(file);
    selectedId.value = block.id;
    problem.value = null;
    await change(addBlock(overlay.value, block));
  } catch (error) {
    problem.value = errorText(error);
  }
}
function remove(): void {
  if (selected.value) void change(removeBlock(overlay.value, selected.value.id));
}
function move(delta: -1 | 1): void {
  if (selected.value) void change(moveBlock(overlay.value, selected.value.id, delta));
}

function setText(block: Block, change: Partial<TextContent>): void {
  void edit(withText(block, change));
}
function placeholder(block: Block, token: string): void {
  const text = textOf(block);
  if (!text || !token) return;
  const inserted = insertAt(text.text, token, area.value ? area.value.selectionStart : null);
  setText(block, { text: inserted.text });
}
const hex = (color: Color): string => colorHex(color);
function setColor(block: Block, event: Event): void {
  const text = textOf(block);
  if (text) setText(block, { color: colorFromHex((event.target as HTMLInputElement).value, text.color.alpha) });
}
const number = (event: Event): number => Number.parseFloat((event.target as HTMLInputElement).value);

function setLogo(block: Block, change: { opacity?: number; tint?: Color | null }): void {
  if (!("logo" in block.content)) return;
  const logo = { ...block.content.logo._0 };
  if (change.opacity !== undefined) logo.opacity = change.opacity;
  if (change.tint !== undefined) {
    if (change.tint === null) delete logo.tint;
    else logo.tint = change.tint;
  }
  void edit({ ...block, content: { logo: { _0: logo } } });
}
async function replaceLogo(block: Block): Promise<void> {
  const file = await open({ title: t("Choose File…"), directory: false, multiple: false, filters: [{ name: t("Picture"), extensions: ["png", "jpg", "jpeg", "tif", "tiff"] }] });
  if (typeof file !== "string") return;
  try {
    const fresh = await api.logoBlock(file);
    const old = logoOf(block);
    if (!old || !("logo" in fresh.content)) return;
    // The new picture keeps the block's place, size, opacity and tint; its id is the new one, which is what holds the picture in Rust.
    const logo = { ...fresh.content.logo._0, opacity: old.opacity, ...(old.tint ? { tint: old.tint } : {}) };
    await change(replaceBlockAt(overlay.value, block.id, { ...fresh, placement: block.placement, content: { logo: { _0: logo } } }));
    selectedId.value = fresh.id;
  } catch (error) {
    problem.value = errorText(error);
  }
}
function replaceBlockAt(current: Overlay, id: string, next: Block): Overlay {
  return { ...current, blocks: current.blocks.map((block) => (block.id === id ? next : block)) };
}

const borderWidth = computed(() => overlay.value.border?.top ?? 0);
const borderColor = computed(() => overlay.value.border?.color ?? { red: 0, green: 0, blue: 0, alpha: 1 });
const bordered = computed(() => hasBorder(overlay.value));

// MARK: Presets

const chosen = computed(() => answer.value?.presets.find((preset) => preset.id === answer.value?.presetId) ?? null);
function choosePreset(event: Event): void {
  const id = (event.target as HTMLSelectElement).value;
  if (id) void presetAction({ action: "apply", id });
  else void presetAction({ action: "detach" });
}
function startNaming(kind: "save" | "rename"): void {
  presetName.value = kind === "rename" ? (chosen.value?.name ?? "") : "";
  naming.value = kind;
}
async function commitName(): Promise<void> {
  const name = presetName.value.trim();
  if (!name) return;
  const kind = naming.value;
  naming.value = null;
  if (kind === "save") await presetAction({ action: "save", name });
  else if (chosen.value) await presetAction({ action: "rename", id: chosen.value.id, name });
}
async function importPreset(): Promise<void> {
  const file = await open({ title: t("Import…"), directory: false, multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
  if (typeof file === "string") await presetAction({ action: "import", path: file });
}
async function exportPreset(): Promise<void> {
  if (!chosen.value) return;
  const file = await save({ title: t("Export…"), defaultPath: `${chosen.value.name}.json`, filters: [{ name: "JSON", extensions: ["json"] }] });
  if (typeof file === "string") await presetAction({ action: "export", id: chosen.value.id, path: file });
}
async function confirmDelete(): Promise<void> {
  deleting.value = false;
  if (chosen.value) await presetAction({ action: "delete", id: chosen.value.id });
}
</script>

<template>
  <fieldset v-if="answer" class="export-section" :aria-label="t('Overlay')">
    <legend>{{ t("Overlay") }}</legend>
    <label class="export-row">
      <input type="checkbox" role="switch" :checked="answer.enabled" @change="setOverlayEnabled(($event.target as HTMLInputElement).checked)" />
      <span>{{ t("Overlay") }}</span>
    </label>
    <p class="export-hint">{{ t("Draws text, a border and logos onto the exported picture. Only JPEG, PNG and 16-bit TIFF take an overlay.") }}</p>
    <p v-if="problem" class="export-message" role="alert">{{ problem }}</p>

    <template v-if="answer.enabled">
      <div class="export-row">
        <label for="overlay-preset">{{ t("Preset") }}</label>
        <select id="overlay-preset" :value="answer.presetId ?? ''" :title="t('Starts the overlay from a saved preset. Changes you make stay with this project until you update the preset.')" @change="choosePreset">
          <option value="">{{ t("None") }}</option>
          <option v-for="preset in answer.presets" :key="preset.id" :value="preset.id">{{ preset.name }}</option>
        </select>
        <button type="button" class="btn icon" :aria-label="t('Preset Actions')" :title="t('Save, rename, duplicate, delete, import and export presets')" aria-haspopup="menu" @click="openActions($event)">
          <Icon name="gear" size="12px" />
        </button>
      </div>
      <div v-if="chosen && answer.isModified" class="export-row">
        <span class="export-hint grow">{{ t("Changed") }}</span>
        <button v-if="!chosen.isBundled" type="button" class="btn" :title="t('Saves the changes into the preset %@, so every project that chooses it gets them', chosen.name)" @click="presetAction({ action: 'update' })">{{ t("Update Preset") }}</button>
        <button type="button" class="btn" :title="t('Takes the changes back: the overlay is the preset again')" @click="presetAction({ action: 'apply', id: chosen.id })">{{ t("Reset") }}</button>
      </div>
      <form v-if="naming" class="export-row" @submit.prevent="commitName()">
        <input v-model="presetName" class="fr-field" :aria-label="t('Name')" />
        <button type="submit" class="btn primary" :disabled="!presetName.trim()">{{ t("Save") }}</button>
        <button type="button" class="btn" @click="naming = null">{{ t("Cancel") }}</button>
      </form>
      <p v-if="answer.skipped.length" class="export-hint">{{ answer.skipped.join(", ") }}</p>

      <h3 class="export-hint">{{ t("Blocks") }}</h3>
      <ul class="export-blocks" role="listbox" :aria-label="t('Overlay blocks')">
        <li v-for="block in overlay.blocks" :key="block.id" role="option" :aria-selected="block.id === selectedId">
          <button type="button" class="grow" @click="selectedId = block.id">{{ blockTitle(block) }}</button>
        </li>
      </ul>
      <div class="export-row">
        <button type="button" class="btn" :title="t('Adds a text block. {Objekt}, {Zeitraum} and the other placeholders are filled from the project.')" @click="addText()">{{ t("Add Text") }}</button>
        <button type="button" class="btn" :title="t('Adds a picture, for example a signature or a logo, from a PNG, JPEG or TIFF file.')" @click="addLogo()">{{ t("Add Logo…") }}</button>
        <button type="button" class="btn" :disabled="!selected || !canMove(overlay, selected.id, -1)" :title="t('Move the selected block up in the list. The blocks are drawn from top to bottom.')" @click="move(-1)">{{ t("Move Block Up") }}</button>
        <button type="button" class="btn" :disabled="!selected || !canMove(overlay, selected.id, 1)" :title="t('Move the selected block down in the list. The blocks are drawn from top to bottom.')" @click="move(1)">{{ t("Move Block Down") }}</button>
        <button type="button" class="btn" :disabled="!selected" :title="t('Remove the selected block')" @click="remove()">{{ t("Remove Block") }}</button>
      </div>

      <template v-if="selected">
        <template v-if="textOf(selected)">
          <h3 class="export-hint">{{ t("Text Block") }}</h3>
          <textarea ref="area" class="fr-field" rows="3" :aria-label="t('Overlay text')" :value="textOf(selected)?.text" :title="t('One line per row. Placeholders in braces, such as {Objekt}, are filled from the project.')" @input="setText(selected, { text: ($event.target as HTMLTextAreaElement).value })"></textarea>
          <div class="export-row">
            <label for="overlay-placeholder">{{ t("Insert Placeholder") }}</label>
            <select id="overlay-placeholder" :title="t('Inserts a placeholder at the cursor. It is replaced by the value from the project when the picture is drawn.')" @change="placeholder(selected, ($event.target as HTMLSelectElement).value); ($event.target as HTMLSelectElement).value = ''">
              <option value="">{{ t("Insert Placeholder") }}</option>
              <option v-for="item in answer.placeholders" :key="item.token" :value="item.token">{{ item.token }}{{ item.value ? ` — ${item.value}` : "" }}</option>
            </select>
          </div>
          <div class="export-row"><span class="label">{{ t("Font") }}</span><span>{{ answer.font }}</span></div>
          <div class="export-row">
            <label for="overlay-face">{{ t("Face") }}</label>
            <select id="overlay-face" :value="textOf(selected)?.fontStyle" @change="setText(selected, { fontStyle: ($event.target as HTMLSelectElement).value })">
              <option value="Regular">{{ t("Regular") }}</option>
              <option value="Bold">{{ t("Bold") }}</option>
            </select>
          </div>
          <div class="export-row">
            <label for="overlay-size">{{ t("Size") }}</label>
            <input id="overlay-size" type="range" :min="SIZE_RANGE[0]" :max="SIZE_RANGE[1]" step="0.1" :value="selected.placement.size" @input="edit(withPlacement(selected, { size: number($event) }))" />
            <output>{{ selected.placement.size.toFixed(1) }}</output>
          </div>
          <div class="export-row">
            <label for="overlay-color">{{ t("Color") }}</label>
            <input id="overlay-color" type="color" :value="hex(textOf(selected)?.color as Color)" @input="setColor(selected, $event)" />
          </div>
          <div class="export-row">
            <label for="overlay-opacity">{{ t("Opacity") }}</label>
            <input id="overlay-opacity" type="range" min="0" max="1" step="0.05" :value="textOf(selected)?.color.alpha" @input="setText(selected, { color: { ...(textOf(selected)?.color as Color), alpha: number($event) } })" />
          </div>
          <div class="export-row">
            <label for="overlay-spacing">{{ t("Line Spacing") }}</label>
            <input id="overlay-spacing" type="range" :min="SPACING_RANGE[0]" :max="SPACING_RANGE[1]" step="0.05" :value="textOf(selected)?.lineSpacing" @input="setText(selected, { lineSpacing: number($event) })" />
          </div>
          <div class="export-row">
            <label for="overlay-align">{{ t("Alignment") }}</label>
            <select id="overlay-align" :value="textOf(selected)?.alignment" @change="setText(selected, { alignment: ($event.target as HTMLSelectElement).value as TextContent['alignment'] })">
              <option value="leading">{{ t("Left") }}</option>
              <option value="center">{{ t("Center") }}</option>
              <option value="trailing">{{ t("Right") }}</option>
            </select>
          </div>
          <label class="export-row">
            <input type="checkbox" :checked="!!textOf(selected)?.shadow" @change="setText(selected, { shadow: ($event.target as HTMLInputElement).checked ? { offsetX: 0.1, offsetY: 0.1, blur: 0.2, color: { red: 0, green: 0, blue: 0, alpha: 0.8 } } : undefined })" />
            <span>{{ t("Shadow") }}</span>
          </label>
          <label class="export-row">
            <input type="checkbox" :checked="!!textOf(selected)?.outline" @change="setText(selected, { outline: ($event.target as HTMLInputElement).checked ? { width: 0.1, color: { red: 0, green: 0, blue: 0, alpha: 1 } } : undefined })" />
            <span>{{ t("Outline") }}</span>
          </label>
        </template>
        <template v-else-if="logoOf(selected)">
          <h3 class="export-hint">{{ t("Logo Block") }}</h3>
          <button type="button" class="btn" :title="t('Replaces the picture of this block with another file. Position, size, opacity and tint stay.')" @click="replaceLogo(selected)">{{ t("Choose File…") }}</button>
          <div class="export-row">
            <label for="logo-height">{{ t("Height") }}</label>
            <input id="logo-height" type="range" :min="LOGO_SIZE_RANGE[0]" :max="LOGO_SIZE_RANGE[1]" step="0.5" :value="selected.placement.size" @input="edit(withPlacement(selected, { size: number($event) }))" />
            <output>{{ selected.placement.size.toFixed(1) }}</output>
          </div>
          <div class="export-row">
            <label for="logo-opacity">{{ t("Opacity") }}</label>
            <input id="logo-opacity" type="range" min="0" max="1" step="0.05" :value="logoOf(selected)?.opacity" @input="setLogo(selected, { opacity: number($event) })" />
          </div>
          <label class="export-row">
            <input type="checkbox" :checked="!!logoOf(selected)?.tint" :title="t('Paints every visible part of the picture in one color and keeps its transparency, for example a black signature on a dark sky.')" @change="setLogo(selected, { tint: ($event.target as HTMLInputElement).checked ? { red: 1, green: 1, blue: 1, alpha: 1 } : null })" />
            <span>{{ t("Tint") }}</span>
            <input v-if="logoOf(selected)?.tint" type="color" :aria-label="t('Tint')" :value="hex(logoOf(selected)?.tint as Color)" @input="setLogo(selected, { tint: colorFromHex(($event.target as HTMLInputElement).value, 1) })" />
          </label>
        </template>

        <h3 class="export-hint">{{ t("Anchor") }}</h3>
        <div class="export-anchors" role="radiogroup" :aria-label="t('Anchor')">
          <button v-for="anchor in ANCHORS" :key="anchor" type="button" role="radio" :aria-checked="selected.placement.anchor === anchor" :aria-label="ANCHOR_NAMES[anchor]()" :title="ANCHOR_NAMES[anchor]()" @click="edit(withPlacement(selected, { anchor }))"></button>
        </div>
        <div class="export-row">
          <label for="margin-x">{{ t("Margin X") }}</label>
          <input id="margin-x" type="number" class="fr-field" :min="MARGIN_RANGE[0]" :max="MARGIN_RANGE[1]" step="0.5" :value="selected.placement.marginX" :title="t('Distance from the anchored edge. For a centered anchor it moves the block to the right.')" @change="edit(withPlacement(selected, { marginX: number($event) }))" />
        </div>
        <div class="export-row">
          <label for="margin-y">{{ t("Margin Y") }}</label>
          <input id="margin-y" type="number" class="fr-field" :min="MARGIN_RANGE[0]" :max="MARGIN_RANGE[1]" step="0.5" :value="selected.placement.marginY" :title="t('Distance from the anchored edge. For a centered anchor it moves the block down.')" @change="edit(withPlacement(selected, { marginY: number($event) }))" />
        </div>
        <div v-if="bordered" class="export-row">
          <label for="anchor-to">{{ t("Anchor to") }}</label>
          <select id="anchor-to" :value="selected.placement.reference" :title="t('Picture keeps the block inside the picture. Whole Canvas lets it sit in the border.')" @change="edit(withPlacement(selected, { reference: ($event.target as HTMLSelectElement).value as 'image' | 'canvas' }))">
            <option value="image">{{ t("Picture") }}</option>
            <option value="canvas">{{ t("Whole Canvas") }}</option>
          </select>
        </div>
      </template>

      <h3 class="export-hint">{{ t("Border") }}</h3>
      <div class="export-row">
        <label for="border-width">{{ t("Border") }}</label>
        <input id="border-width" type="range" :min="BORDER_RANGE[0]" :max="BORDER_RANGE[1]" step="0.5" :value="borderWidth" :title="t('Adds a frame around the picture. The picture is not cropped: the exported file grows by the widths.')" @input="change(withBorder(overlay, number($event)))" />
        <output>{{ borderWidth.toFixed(1) }}</output>
        <input type="color" :aria-label="t('Color')" :disabled="!bordered" :value="hex(borderColor)" @input="change(withBorder(overlay, borderWidth, colorFromHex(($event.target as HTMLInputElement).value, 1)))" />
      </div>
    </template>

    <FramesMenu v-if="actions" :x="actions.x" :y="actions.y" :entries="actionEntries" :label="t('Preset Actions')" @close="actions = null" />
    <div v-if="deleting" class="export-scrim" @keydown.esc="deleting = false">
      <div class="export-dialog" role="alertdialog" :aria-label="t('Delete…')">
        <h2>{{ t("Delete…") }}</h2>
        <p>{{ t("Projects that use it keep their overlay as it is. This cannot be undone.") }}</p>
        <div class="actions">
          <button ref="cancelDelete" type="button" class="btn primary" @click="deleting = false">{{ t("Cancel") }}</button>
          <button type="button" class="btn danger" @click="confirmDelete()">{{ t("Delete") }}</button>
        </div>
      </div>
    </div>
  </fieldset>
</template>
