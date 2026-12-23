<script setup lang="ts">
import { computed, ref } from "vue";
import { t, translate } from "../i18n";
import { openDialog, openRawSensorDialog, showHeader, showStep, state } from "../state";
import { withShortcut } from "../commands";
import { openInGraxpert } from "../projectState";
import Icon from "./Icon.vue";
import SquareTile from "./SquareTile.vue";
import TileGrid from "./TileGrid.vue";

// The "Image" section at the top of the processing steps' panels: four square icon tiles in one row to open and export the image on the
// canvas (SIDEREA-227), and what is known about it: file name, size, channels and the capture information of the header.
const expanded = ref(true);

const rows = computed(() => {
  const doc = state.doc;
  if (!doc) return [];
  return [
    { label: t("File"), value: doc.name },
    { label: t("Size"), value: `${doc.width} × ${doc.height}` },
    { label: t("Channels"), value: doc.channels === 3 ? "RGB" : t("Mono") },
    ...doc.fields.map((field) => ({ label: translate(field.label), value: translate(field.value) })),
  ];
});
const canShowHeader = computed(() => state.doc !== null && /\.(fits?|fts|xisf)$/i.test(state.doc.name));
</script>

<template>
  <section class="image-section" :aria-label="t('Image')">
    <button class="head" :aria-expanded="expanded" @click="expanded = !expanded">
      <Icon name="file" />
      <span class="title">{{ t("Image") }}</span>
      <Icon :name="expanded ? 'chevd' : 'chev'" />
    </button>
    <div v-if="expanded" class="body">
      <TileGrid :columns="4" :label="t('Image actions')">
        <SquareTile :title="withShortcut(t('Open Image…'), 'file.openImage')" :disabled="state.busy" @click="openDialog()">
          <Icon name="open" size="var(--tile-icon-small)" class="tile-icon" />
          <span class="tile-label">{{ t("Open") }}</span>
        </SquareTile>
        <SquareTile :title="t('Export… (the Export step)')" :disabled="!state.doc || state.busy" @click="showStep('export')">
          <Icon name="export" size="var(--tile-icon-small)" class="tile-icon" />
          <span class="tile-label">{{ t("Export") }}</span>
        </SquareTile>
        <SquareTile :title="t('Open Raw Sensor Data…')" :disabled="state.busy" @click="openRawSensorDialog()">
          <Icon name="raw" size="var(--tile-icon-small)" class="tile-icon" />
          <span class="tile-label">RAW</span>
        </SquareTile>
        <SquareTile :title="withShortcut(state.waitingForGraxpert.length > 0 ? t('Open in GraXpert (waiting for the result of an earlier one)') : t('Open in GraXpert'), 'image.openInGraxpert')" :disabled="!state.doc || state.busy" @click="openInGraxpert()">
          <Icon name="graxpert" size="var(--tile-icon-small)" class="tile-icon" />
          <span class="tile-label">GraXpert</span>
        </SquareTile>
      </TileGrid>
      <dl v-if="rows.length > 0" class="facts">
        <template v-for="row in rows" :key="row.label">
          <dt>{{ row.label }}</dt>
          <dd :title="row.value">{{ row.value }}</dd>
        </template>
      </dl>
      <p v-else class="none">{{ t("No image open.") }}</p>
      <button v-if="canShowHeader" class="btn header-button" @click="showHeader()"><Icon name="info" />{{ t("File header…") }}</button>
    </div>
  </section>
</template>

<style scoped>
.image-section {
  border-bottom: var(--hairline) solid var(--line);
}
.head {
  display: flex;
  align-items: center;
  gap: var(--s-8);
  width: 100%;
  height: var(--h-row);
  padding: 0 var(--s-12);
  background: var(--chrome);
  border: 0;
  text-align: left;
  color: var(--muted);
}
.head .title {
  flex: 1;
  color: var(--text);
  font-weight: var(--fw-strong);
}
.body {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  padding: var(--s-12);
}
.tile-icon {
  margin-top: var(--s-12);
  color: var(--icon);
}
.tile-label {
  margin-top: var(--s-4);
  padding: 0 var(--s-2);
  max-width: 100%;
  font-size: var(--fs-xs);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.facts {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: var(--s-4) var(--s-8);
  margin: 0;
  font-size: var(--fs-s);
}
.facts dt {
  color: var(--muted);
}
.facts dd {
  margin: 0;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: right;
}
.none {
  margin: 0;
  color: var(--muted);
  font-size: var(--fs-s);
}
.header-button {
  align-self: flex-start;
}
</style>
