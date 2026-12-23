<script setup lang="ts">
import { computed, reactive } from "vue";
import { t } from "../../i18n";
import * as api from "../api";
import { errorText } from "../../api";
import { formOf, isReversed, isSavable, todayIn, validityOf } from "../logic/validity";
import { frames, loadMasters } from "../state";
import FramesDialog from "./FramesDialog.vue";

// The nights a master is valid for (SIDEREA-217): a start and an end, each with "Unlimited"; "Use Standard" goes back to what the kind of
// master has. The package reads and writes nights as yyyy-MM-dd; the date fields of the web view do the same.
const request = frames.validity;
const form = reactive(request ? formOf({ from: request.from, until: request.until }, todayIn(frames.snapshot.timeZone)) : formOf({ from: null, until: null }, ""));
const reversed = computed(() => isReversed(form));
const savable = computed(() => isSavable(form));

async function save(validity: ReturnType<typeof validityOf> | null): Promise<void> {
  const current = frames.validity;
  if (!current) return;
  frames.validity = null;
  try {
    await api.masterValidity(current.id, current.project, validity);
  } catch (error) {
    frames.message = errorText(error);
  }
  await loadMasters();
}
</script>

<template>
  <FramesDialog v-if="request" :title="t('Validity of “%@”', request.name)" width="min(520px, 94%)" @close="frames.validity = null">
    <form class="form" @submit.prevent="savable && save(validityOf(form))">
      <p class="fr-muted lead">{{ t("A master is only suggested for sessions whose nights lie in this period. Darks and bias normally stay valid for a camera without limit: end them when you take new ones. A flat is valid as long as the optics stay as they are.") }}</p>
      <div class="limit">
        <label for="validity-from" class="fr-muted label">{{ t("From") }}</label>
        <input id="validity-from" v-model="form.from" data-initial class="fr-field" type="date" :disabled="form.fromUnlimited" />
        <label class="check"><input v-model="form.fromUnlimited" type="checkbox" />{{ t("Unlimited") }}</label>
      </div>
      <div class="limit">
        <label for="validity-until" class="fr-muted label">{{ t("Until") }}</label>
        <input id="validity-until" v-model="form.until" class="fr-field" type="date" :disabled="form.untilUnlimited" />
        <label class="check"><input v-model="form.untilUnlimited" type="checkbox" />{{ t("Unlimited") }}</label>
      </div>
      <p v-if="reversed" class="warn" role="alert">{{ t("The start is after the end.") }}</p>
      <footer>
        <button type="button" class="fr-btn-ghost" :title="t('Go back to what the kind of master has by default')" @click="save(null)">{{ t("Use Standard") }}</button>
        <span class="grow"></span>
        <button type="button" class="btn" @click="frames.validity = null">{{ t("Cancel") }}</button>
        <button type="submit" class="btn primary" :disabled="!savable">{{ t("Save") }}</button>
      </footer>
    </form>
  </FramesDialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: var(--s-12);
}
.lead {
  margin: 0;
  line-height: var(--lh-text);
}
.limit {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.label {
  width: 56px;
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-6);
}
.warn {
  margin: 0;
  color: var(--accent-ink);
}
footer {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.grow {
  flex: 1;
}
</style>
