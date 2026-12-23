<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { t } from "../../i18n";
import FramesDialog from "../../frames/components/FramesDialog.vue";
import { changeVariants, stack } from "../state";
import type { VariantDto, VariantEdit } from "../types";

// The stack variants (Swift `StackVariantsSheet`): other flats, darks or bias for some cells of the calibration, or only some sessions, stacked
// along with the project's own so the results can be compared. Each change is made at once in the project; Rust says what a run would do.
const data = computed(() => stack.variants);
const confirmDelete = ref<VariantDto | null>(null);
// "Try as Variant…" opens the dialog on the variant it made, with the cell it came from ringed until something is chosen. A variant that
// was made that way and left without any choice is dropped again when the dialog closes (Swift: `StackVariantsSheet`).
const focus = ref(stack.variantsFocus);
stack.variantsFocus = null;
const focusedArticle = ref<HTMLElement | null>(null);
onMounted(async () => {
  await nextTick();
  focusedArticle.value?.scrollIntoView({ block: "nearest" });
});
const isFocused = (variant: VariantDto): boolean => focus.value?.variant === variant.id;
const isEmpty = (variant: VariantDto): boolean => variant.cells.every((cell) => cell.selected === "project") && !variant.hasOwnSessions;
async function change(edit: VariantEdit): Promise<void> {
  if (edit.kind === "choose" || edit.kind === "chooseSession") focus.value = null;
  await changeVariants(edit);
}
async function close(): Promise<void> {
  const tried = focus.value ? data.value?.variants.find((variant) => variant.id === focus.value?.variant) : undefined;
  focus.value = null;
  stack.dialog = null;
  if (tried && isEmpty(tried)) await changeVariants({ kind: "delete", id: tried.id });
}
const checked = (event: Event): boolean => (event.target as HTMLInputElement).checked;
const selected = (event: Event): string => (event.target as HTMLSelectElement).value;

async function remove(): Promise<void> {
  const variant = confirmDelete.value;
  confirmDelete.value = null;
  if (variant) await changeVariants({ kind: "delete", id: variant.id });
}
</script>

<template>
  <FramesDialog :title="t('Stack Variants')" width="min(960px, 96%)" @close="close()">
    <div v-if="data" class="variants">
      <p v-if="data.isMosaic" class="muted">{{ t("Stack variants work on plain stacks, not on a mosaic. Switch the mosaic mode off to stack them.") }}</p>
      <template v-else>
        <p class="muted">{{ t("Stack the same lights with other flats, darks or bias, or only the lights of some sessions. A run stacks the project and every variant that is ticked; you compare the results and keep one.") }}</p>
        <p class="muted">{{ t("Every variant needs extra disk space for its steps, extra time and extra memory: a run holds all results in memory until it is over.") }}</p>
        <div class="bar">
          <button type="button" class="btn primary" data-initial @click="changeVariants({ kind: 'add' })">{{ t("Add Variant") }}</button>
          <button type="button" class="btn" :disabled="!data.canSplitBySession" @click="changeVariants({ kind: 'addPerSession' })">{{ t("One Variant per Session") }}</button>
        </div>
        <p v-if="data.variants.length === 0" class="muted">{{ t("No variants yet. A variant takes other flats, darks or bias for some cells of the calibration, or stacks only some sessions.") }}</p>
        <article v-for="variant in data.variants" :key="variant.id" :ref="(element) => { if (isFocused(variant)) focusedArticle = element as HTMLElement | null; }" class="variant" :class="{ tried: isFocused(variant) }">
          <header>
            <label class="check"><input type="checkbox" :checked="variant.stacks" :aria-label="t('Stack variant %@', variant.name)" @change="changeVariants({ kind: 'stacks', id: variant.id, value: checked($event) })" />{{ t("Stack") }}</label>
            <input class="name" type="text" :value="variant.name" :aria-label="t('Variant name')" @change="changeVariants({ kind: 'rename', id: variant.id, name: ($event.target as HTMLInputElement).value })" />
            <span class="muted">{{ variant.summary }}</span>
            <button type="button" class="fr-btn-ghost" :aria-label="t('Delete variant %@', variant.name)" @click="confirmDelete = variant">{{ t("Delete Variant") }}</button>
          </header>
          <p v-for="note in variant.notes" :key="note" class="note">{{ note }}</p>
          <table v-if="variant.cells.length > 0">
            <thead><tr><th scope="col">{{ t("calibration.column.session") }}</th><th scope="col">{{ t("Calibration") }}</th><th scope="col">{{ t("In the project") }}</th><th scope="col">{{ t("In this variant") }}</th></tr></thead>
            <tbody>
              <tr v-for="cell in variant.cells" :key="cell.slot" :class="{ marked: isFocused(variant) && focus?.slot === cell.slot }" :aria-current="isFocused(variant) && focus?.slot === cell.slot ? 'true' : undefined">
                <td>{{ cell.sessionTitle }}</td>
                <td>{{ cell.columnTitle }}</td>
                <td class="muted">{{ cell.projectText }}</td>
                <td>
                  <select :value="cell.selected" :aria-label="`${cell.sessionTitle} ${cell.columnTitle}`" @change="change({ kind: 'choose', id: variant.id, slot: cell.slot, option: selected($event) })">
                    <option v-for="option in cell.options" :key="option.id" :value="option.id" :title="option.detail">{{ option.title }}</option>
                  </select>
                </td>
              </tr>
            </tbody>
          </table>
          <p v-else class="muted">{{ t("The calibration has no cells yet. Add lights in the Frames step.") }}</p>
          <fieldset v-if="variant.sessions.length > 1">
            <legend>{{ t("Lights of these sessions") }}</legend>
            <label v-for="session in variant.sessions" :key="session.id" class="check">
              <input type="checkbox" :checked="session.chosen" @change="change({ kind: 'chooseSession', id: variant.id, session: session.id, value: checked($event) })" />
              {{ session.title }} <span class="muted">{{ session.summary }}<template v-if="session.isExcludedInProject"> · {{ t("Excluded in the project") }}</template></span>
            </label>
            <button v-if="variant.hasOwnSessions" type="button" class="btn" @click="changeVariants({ kind: 'resetSessions', id: variant.id })">{{ t("As in Project") }}</button>
          </fieldset>
          <button v-if="variant.orphans > 0" type="button" class="btn" @click="changeVariants({ kind: 'clearOrphans', id: variant.id })">{{ t("Clear Choices That Are Gone") }}</button>
        </article>
      </template>
    </div>
    <footer><button type="button" class="btn" @click="close()">{{ t("Done") }}</button></footer>
    <FramesDialog v-if="confirmDelete" :title="t('Delete Variant')" alert @close="confirmDelete = null">
      <p class="muted">{{ confirmDelete.name }}</p>
      <footer>
        <button type="button" class="btn primary" @click="confirmDelete = null">{{ t("Cancel") }}</button>
        <button type="button" class="btn danger" @click="remove()">{{ t("Delete Variant") }}</button>
      </footer>
    </FramesDialog>
  </FramesDialog>
</template>

<style scoped>
.variants {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  overflow: auto;
  min-height: 10rem;
}
p {
  margin: 0;
}
.muted {
  color: var(--muted);
}
.bar {
  display: flex;
  gap: var(--s-8);
}
.variant {
  display: flex;
  flex-direction: column;
  gap: var(--s-6);
  padding: var(--s-8);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
}
.variant header {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.name {
  height: var(--h-field);
  padding: 0 var(--s-8);
  background: var(--field);
  color: var(--text);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  min-width: 12rem;
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-6);
}
.note {
  font-size: var(--fs-s);
}
table {
  border-collapse: collapse;
}
tr.marked td {
  box-shadow: inset 0 var(--hairline) 0 var(--accent), inset 0 calc(-1 * var(--hairline)) 0 var(--accent);
  background: var(--accent-soft);
}
th,
td {
  text-align: left;
  padding: var(--s-2) var(--s-12) var(--s-2) 0;
  font-weight: normal;
}
thead th {
  color: var(--muted);
  border-bottom: var(--hairline) solid var(--line);
}
select {
  height: var(--h-field);
  background: var(--field);
  color: var(--text);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  max-width: 22rem;
}
fieldset {
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
