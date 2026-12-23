<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { focusTarget } from "../logic/squareTileGrid";
import { isOffered } from "../logic/imageParameters";
import type { ModuleInfo } from "../logic/parameters";
import { t } from "../i18n";
import { selectModule, state } from "../state";
import ModuleIcon from "./ModuleIcon.vue";
import SquareTile from "./SquareTile.vue";
import TileGrid from "./TileGrid.vue";

// The modules of a processing step as square tiles, three per row, in the recommended order (SIDEREA-224). A click opens the module's
// inspector, a second click closes it; exactly one is open at a time. The arrow keys move the focus through the grid (left and right one
// tile, up and down one row), Space and Return open the focused one. A module that combines two images waits for a second open image
// (SIDEREA-266; the same rule as `Workspace.isOffered` of the Swift app).
const props = defineProps<{ modules: ModuleInfo[] }>();
const COLUMNS = 3;

const tiles = ref<InstanceType<typeof SquareTile>[]>([]);

async function move(from: number, offset: number): Promise<void> {
  const target = focusTarget(from, offset, props.modules.length);
  await nextTick();
  (tiles.value[target]?.$el as HTMLElement | undefined)?.focus();
}

const imageCount = computed(() => Object.keys(state.windows).length);
const unavailable = (module: ModuleInfo): boolean => !state.doc || !isOffered(module, imageCount.value);
const tip = (module: ModuleInfo): string =>
  isOffered(module, imageCount.value) ? module.name : t('%@: combines the image with a second one, which needs a second open image.', module.name);
</script>

<template>
  <TileGrid :columns="COLUMNS" :label="t('Modules')">
    <SquareTile
      v-for="(module, index) in modules"
      :key="module.id"
      ref="tiles"
      :open="module.id === state.selectedId"
      :disabled="unavailable(module)"
      :title="tip(module)"
      @click="selectModule(module.id)"
      @keydown.left.prevent="move(index, -1)"
      @keydown.right.prevent="move(index, 1)"
      @keydown.up.prevent="move(index, -COLUMNS)"
      @keydown.down.prevent="move(index, COLUMNS)"
    >
      <!-- The colours stay on the open tile; only the plain parts of the icon change, from `icon` to `text`. -->
      <span class="icon">
        <ModuleIcon :name="module.icon" size="var(--tile-icon)" :neutral="module.id === state.selectedId ? 'var(--text)' : 'var(--icon)'" />
      </span>
      <span class="name">{{ module.name }}</span>
      <span class="number" :class="{ on: module.id === state.selectedId }">{{ index + 1 }}</span>
    </SquareTile>
  </TileGrid>
</template>

<style scoped>
.icon {
  margin-top: var(--s-12);
}
.name {
  margin-top: var(--s-4);
  padding: 0 var(--s-4);
  font-size: var(--fs-xs);
  line-height: var(--lh);
  text-align: center;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.number {
  position: absolute;
  left: var(--s-6);
  top: var(--s-4);
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--muted);
}
.number.on {
  color: var(--accent);
}
</style>
