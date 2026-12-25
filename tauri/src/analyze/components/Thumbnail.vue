<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import * as api from "../api";
import type { Picture } from "../types";

// The small picture of a frame in the table (96 px at most, its own stretch). Pictures are kept for as long as the window lives, so scrolling
// back does not read them again; a frame that cannot be read leaves the box empty.
const props = defineProps<{ url: string }>();
const canvas = ref<HTMLCanvasElement | null>(null);

const held = new Map<string, Picture | null>();
const asked = new Map<string, Promise<Picture | null>>();

function ask(url: string): Promise<Picture | null> {
  const known = asked.get(url);
  if (known) return known;
  const made = api
    .thumbnail(url)
    .then((picture) => (held.set(url, picture), picture))
    .catch(() => (held.set(url, null), null));
  asked.set(url, made);
  return made;
}

async function draw(): Promise<void> {
  const url = props.url;
  const picture = held.has(url) ? (held.get(url) ?? null) : await ask(url);
  const target = canvas.value;
  if (!picture || !target || url !== props.url) return;
  target.width = picture.width;
  target.height = picture.height;
  target.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(picture.rgba), picture.width, picture.height), 0, 0);
}

onMounted(() => void draw());
watch(() => props.url, () => void draw());
</script>

<template>
  <canvas ref="canvas" class="thumb" aria-hidden="true"></canvas>
</template>

<style scoped>
.thumb {
  width: 56px;
  height: 38px;
  object-fit: contain;
  background: var(--canvas);
  border-radius: 2px; /* carbon-ok: thumbnail corner, meant to be nearly square (Carbon has no --r-s) */
  display: block;
}
</style>
