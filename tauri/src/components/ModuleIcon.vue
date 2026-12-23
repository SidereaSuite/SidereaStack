<script setup lang="ts">
import { computed, useId } from "vue";
import { iconPartUrl } from "../assets/iconFiles";
import { colorVariable, gradientStops, GRADIENTS, layersOf } from "../logic/moduleIcons";
import Icon from "./Icon.vue";

// A module's icon in colour (SIDEREA-226): the layers of `ModuleIconTable` stacked, each a mask of its SVG painted with a theme colour or
// a gradient; the plain parts take `neutral`. A name without a coloured definition draws the monochrome icon in `neutral`.
const props = withDefaults(defineProps<{ name: string; size?: string; neutral?: string }>(), {
  size: "var(--icon-size)",
  neutral: "var(--icon)",
});

const uid = useId();
const layers = computed(() => layersOf(props.name));

function layerStyle(part: string, opacity: number): Record<string, string> {
  const url = iconPartUrl(props.name, part);
  return { "--layer-mask": url ? `url("${url}")` : "none", opacity: String(opacity), visibility: url ? "visible" : "hidden" };
}

function paint(token: string, paintKind: string): string | undefined {
  if (paintKind === "neutral") return props.neutral;
  if (paintKind === "color") return `var(${colorVariable(token)})`;
  return undefined;
}

function vector(token: string): { x1: number; y1: number; x2: number; y2: number } | null {
  const gradient = GRADIENTS[token];
  return gradient ? { x1: gradient.start[0], y1: gradient.start[1], x2: gradient.end[0], y2: gradient.end[1] } : null;
}
</script>

<template>
  <span v-if="layers" class="module-icon" :style="{ '--icon-box': size }" aria-hidden="true">
    <template v-for="layer in layers" :key="layer.part">
      <span v-if="layer.paint !== 'gradient'" class="layer" :style="{ ...layerStyle(layer.part, layer.opacity), background: paint(layer.token, layer.paint) }"></span>
      <span v-else-if="vector(layer.token)" class="layer" :style="layerStyle(layer.part, layer.opacity)">
        <svg viewBox="0 0 24 24" width="100%" height="100%" preserveAspectRatio="none">
          <defs>
            <linearGradient :id="`${uid}-${layer.token}`" gradientUnits="userSpaceOnUse" v-bind="vector(layer.token) ?? {}">
              <stop v-for="stop in gradientStops(GRADIENTS[layer.token]!)" :key="stop.offset" :offset="stop.offset" :style="{ stopColor: `var(${stop.variable})` }" />
            </linearGradient>
          </defs>
          <rect width="24" height="24" :fill="`url(#${uid}-${layer.token})`" />
        </svg>
      </span>
    </template>
  </span>
  <span v-else class="module-icon plain" :style="{ color: neutral }"><Icon :name="name" :size="size" /></span>
</template>

<style scoped>
.module-icon {
  position: relative;
  display: inline-block;
  flex: none;
  width: var(--icon-box);
  height: var(--icon-box);
}
.module-icon.plain {
  display: inline-flex;
}
.layer {
  position: absolute;
  inset: 0;
  -webkit-mask: var(--layer-mask) center / contain no-repeat;
  mask: var(--layer-mask) center / contain no-repeat;
}
.layer svg {
  display: block;
}
</style>
