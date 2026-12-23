<script setup lang="ts">
import { computed, ref } from "vue";
import { t } from "../../i18n";
import { analyze, retryField, cancelField } from "../state";

// What the plate solve of the reference frame found (Swift `ImageContentPanel`): where the image points, how large and how turned it is and
// the objects in it. Hovering or focusing an object emphasises it in the preview. A frame that could not be solved says why and takes the
// focal length and the pixel size for another try.
const field = computed(() => analyze.field);
const open = ref(true);
const focal = ref("");
const pixel = ref("");

const idleText = computed(() => {
  switch (field.value?.idle) {
    case "notMeasured":
      return t("Waiting for the measurement");
    case "waitingForAnalysis":
      return t("Waiting for the analysis");
    default:
      return t("Not solved");
  }
});
const number = (text: string): number | null => {
  const value = Number.parseFloat(text.replace(",", "."));
  return Number.isFinite(value) && value > 0 ? value : null;
};
function retry(): void {
  void retryField(number(focal.value) ?? field.value?.focalLength ?? null, number(pixel.value) ?? field.value?.pixelSize ?? null);
}
const facts = computed(() => {
  const solved = field.value?.solved;
  if (!solved) return [];
  const rows: [string, string][] = [[t("Center"), solved.center]];
  if (solved.constellation) rows.push([t("Constellation"), solved.constellation]);
  rows.push([t("Field"), solved.fieldSize], [t("Rotation"), solved.rotation], [t("Pixel scale"), solved.pixelScale], [t("Solution"), solved.solution]);
  return rows;
});
</script>

<template>
  <section class="content" :aria-label="t('Image content')">
    <button type="button" class="head" :aria-expanded="open" @click="open = !open">
      <span class="chevron" aria-hidden="true">{{ open ? "▾" : "▸" }}</span>
      <span class="title">{{ t("Image content") }}</span>
    </button>
    <div v-if="open && field" class="body">
      <p v-if="field.state === 'idle'" class="muted" role="status">{{ idleText }}</p>
      <div v-else-if="field.state === 'solving'" role="status">
        <p class="muted">{{ t("Reading the catalog and matching the stars. The first solve in a session takes a few seconds longer.") }}</p>
        <progress :value="field.fraction" max="1" :aria-label="t('Image content')"></progress>
        <button type="button" class="btn" @click="cancelField()">{{ t("Cancel") }}</button>
      </div>
      <div v-else-if="field.state === 'failed' && field.failure" class="failed">
        <p class="error" role="alert">{{ field.failure.cancelled ? t("Not solved") : t("Not found – %@", field.failure.message) }}</p>
        <p v-if="field.failure.hint" class="muted">{{ field.failure.hint }}</p>
        <label class="field">{{ t("Focal length (mm)") }}<input v-model="focal" class="fr-field" inputmode="decimal" :placeholder="field.focalLength ? String(field.focalLength) : ''" /></label>
        <label class="field">{{ t("Pixel size (µm)") }}<input v-model="pixel" class="fr-field" inputmode="decimal" :placeholder="field.pixelSize ? String(field.pixelSize) : ''" /></label>
        <button type="button" class="btn primary" @click="retry()">{{ t("Try Again") }}</button>
      </div>
      <template v-else-if="field.state === 'solved' && field.solved">
        <dl class="facts">
          <template v-for="[label, value] in facts" :key="label">
            <dt>{{ label }}</dt>
            <dd>{{ value }}</dd>
          </template>
        </dl>
        <h3 class="subtitle">{{ t("Objects in the image") }}</h3>
        <p v-if="field.solved.rows.length === 0" class="muted">{{ t("The catalog has no objects in this field.") }}</p>
        <ul v-else class="objects">
          <li
            v-for="row in field.solved.rows"
            :key="row.id"
            tabindex="0"
            :aria-label="row.spoken"
            :title="t('Highlights the object in the image.')"
            @mouseenter="analyze.highlighted = row.id"
            @mouseleave="analyze.highlighted = null"
            @focus="analyze.highlighted = row.id"
            @blur="analyze.highlighted = null"
          >
            <span class="name">{{ row.title }}</span>
            <span class="details muted">{{ row.details }}</span>
          </li>
        </ul>
      </template>
    </div>
  </section>
</template>

<style scoped>
.content {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background: var(--panel);
  border-left: var(--hairline) solid var(--line);
}
.head {
  display: flex;
  align-items: center;
  gap: var(--s-6);
  height: var(--h-row);
  padding: 0 var(--s-12);
  border: 0;
  border-bottom: var(--hairline) solid var(--line);
  background: var(--chrome);
  color: var(--text);
  text-align: left;
}
.title {
  font-weight: var(--fw-strong);
}
.body {
  overflow-y: auto;
  padding: var(--s-8) var(--s-12);
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
.muted {
  color: var(--muted);
  margin: 0;
}
.error {
  color: var(--danger);
  margin: 0;
}
.facts {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: var(--s-4) var(--s-12);
  margin: 0;
  font-size: var(--fs-s);
}
.facts dt {
  color: var(--muted);
}
.facts dd {
  margin: 0;
  min-width: 0;
  overflow-wrap: anywhere;
}
.subtitle {
  margin: var(--s-8) 0 0;
  font-size: var(--fs-s);
  font-weight: var(--fw-strong);
}
.objects {
  list-style: none;
  margin: 0;
  padding: 0;
}
.objects li {
  display: flex;
  flex-direction: column;
  padding: var(--s-4) var(--s-6);
  border-radius: var(--r);
}
.objects li:hover,
.objects li:focus-visible {
  background: var(--accent-soft);
}
.details {
  font-size: var(--fs-xs);
}
.field {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  font-size: var(--fs-s);
}
.failed {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
progress {
  width: 100%;
}
</style>
