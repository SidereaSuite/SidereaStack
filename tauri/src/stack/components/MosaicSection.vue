<script setup lang="ts">
import { computed, ref } from "vue";
import { t } from "../../i18n";
import { changeMosaic, isRunning, solveTileAgain, stack } from "../state";
import { percentText } from "../logic/format";
import type { TileRowDto } from "../types";

// The tiles of a mosaic (Swift `MosaicTilesSection`): per filter the tiles with their frames, exposure and share, how far each is solved,
// the checks of the mosaic, and the outlines on a sky map. The lights are put into tiles in the Frames step; here a tile gets a name and
// the tiles can be cut again from the sky positions.
const mosaic = computed(() => stack.mosaic);
const locked = computed(() => isRunning());
const editing = ref<string | null>(null);
const draft = ref("");

function solveText(row: TileRowDto): string {
  switch (row.solve) {
    case "solved": return t("Solved");
    case "solving": return t("Solving…");
    case "waiting": return t("Waiting");
    case "failed": return row.solveMessage ?? t("Not solved");
    default: return t("Not measured");
  }
}
function startRename(row: TileRowDto): void {
  editing.value = row.id;
  draft.value = row.name ?? "";
}
async function commitRename(row: TileRowDto): Promise<void> {
  if (editing.value !== row.id) return;
  editing.value = null;
  await changeMosaic({ kind: "rename", tile: row.id, name: draft.value.trim() === "" ? null : draft.value });
}
const SEVERITY_MARK = { error: "✕", warning: "!", info: "i" } as const;
</script>

<template>
  <section v-if="mosaic" class="mosaic" :aria-label="t('Tiles')">
    <h3>{{ t("Tiles") }}</h3>
    <p v-if="mosaic.blocking" class="blocking" role="status">{{ t("Mosaic can’t start: %@", mosaic.blocking) }}</p>
    <p v-if="mosaic.tileCount === 0" class="muted">{{ t("No tiles yet.") }}</p>
    <p v-if="mosaic.tilesUnsolved > 0" class="muted">{{ t("The lights are not analyzed yet. The tiles are solved once they are.") }}</p>
    <p v-if="mosaic.unplaced > 0" class="muted">{{ t("%lld lights without a tile", mosaic.unplaced) }}</p>
    <div v-for="table in mosaic.tables" :key="table.filter ?? ''" class="table-wrap">
      <h4 v-if="mosaic.tables.length > 1 || table.filter">{{ table.filter ?? t("No filter") }}</h4>
      <table>
        <thead>
          <tr><th scope="col">{{ t("Tile") }}</th><th scope="col">{{ t("Frames") }}</th><th scope="col">{{ t("Exposure") }}</th><th scope="col">{{ t("mosaic.column.share") }}</th><th scope="col">{{ t("Status") }}</th></tr>
        </thead>
        <tbody>
          <tr v-for="row in table.rows" :key="row.id" :class="row.marked ?? ''">
            <th scope="row">
              <input v-if="editing === row.id" v-model="draft" class="rename" type="text" :aria-label="t('Rename Tile')" autofocus @keydown.enter.prevent="commitRename(row)" @keydown.escape.prevent="editing = null" @blur="commitRename(row)" />
              <template v-else>
                <span>{{ row.title }}</span>
                <button type="button" class="fr-btn-ghost" :disabled="locked" :aria-label="`${t('Rename Tile…')}: ${row.title}`" @click="startRename(row)">{{ t("Rename Tile…") }}</button>
              </template>
            </th>
            <td class="mono">{{ row.frames }}</td>
            <td class="mono">{{ row.exposure ?? "–" }}</td>
            <td class="mono">{{ percentText(row.share) }}<span v-if="row.behind" class="muted"> · {{ row.behind }}</span></td>
            <td><span v-if="row.marked" class="mark" aria-hidden="true">{{ SEVERITY_MARK[row.marked] }}</span> {{ solveText(row) }}
              <button v-if="row.solve === 'failed'" type="button" class="fr-btn-ghost" :disabled="locked" :aria-label="`${t('Solve Again')}: ${row.title}`" @click="solveTileAgain(row.id)">{{ t("Solve Again") }}</button></td>
          </tr>
        </tbody>
      </table>
    </div>
    <ul v-if="mosaic.checks.length > 0" class="checks">
      <li v-for="(check, index) in mosaic.checks" :key="index" :class="check.severity"><span class="mark" aria-hidden="true">{{ SEVERITY_MARK[check.severity] }}</span> {{ check.message }}</li>
    </ul>
    <svg v-if="mosaic.map" class="map" :viewBox="`0 0 ${mosaic.map.width} ${mosaic.map.height}`" role="img" :aria-label="t('Tile outlines')">
      <polygon v-for="outline in mosaic.map.outlines" :key="outline.tile" :points="outline.corners.map((corner) => corner.join(',')).join(' ')" class="outline" :class="{ reference: outline.tile === mosaic.referenceTile }" />
    </svg>
    <div class="actions">
      <button type="button" class="btn" :disabled="locked || mosaic.tileCount === 0" :title="t('Forgets all tiles and the lights you put into a tile by hand, and cuts the tiles from the sky positions of the lights again. Undo brings them back.')" @click="changeMosaic({ kind: 'reset' })">{{ t("Detect Tiles Again") }}</button>
    </div>
  </section>
</template>

<style scoped>
.mosaic {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
}
h3,
h4 {
  margin: 0;
  font-size: var(--fs);
  font-weight: var(--fw-strong);
}
h3 {
  color: var(--muted);
}
p {
  margin: 0;
}
.muted {
  color: var(--muted);
}
.blocking {
  color: var(--danger);
}
table {
  border-collapse: collapse;
}
th,
td {
  text-align: left;
  padding: var(--s-4) var(--s-12) var(--s-4) 0;
  font-weight: normal;
}
thead th {
  color: var(--muted);
  border-bottom: var(--hairline) solid var(--line);
}
tr.error .mark {
  color: var(--danger);
}
tr.warning .mark {
  color: var(--warning);
}
.checks {
  list-style: none;
  margin: 0;
  padding: 0;
}
.checks .error .mark {
  color: var(--danger);
}
.checks .warning .mark {
  color: var(--warning);
}
.rename {
  height: var(--h-field);
  width: 12rem;
}
.map {
  max-width: 24rem;
  border: var(--hairline) solid var(--line);
  background: var(--field);
}
.outline {
  fill: var(--accent-soft);
  stroke: var(--accent);
  stroke-width: 2;
  vector-effect: non-scaling-stroke;
}
.outline.reference {
  stroke-width: 3;
}
</style>
