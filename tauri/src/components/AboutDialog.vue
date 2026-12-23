<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import * as api from "../api";
import { APP_NAME, language, t } from "../i18n";
import { LICENSE_ID, loadLicenses, SOURCE_URL, type LicenseSection } from "../logic/about";
import { state } from "../state";

// About (SIDEREA-271): name, version, licence and where the source code lives, the credits of the sky catalogs (the attribution their licences
// ask for, from Rust in the app's language), and the licences of the libraries the app contains (the list written by `pnpm gen:licenses`).
// The app opens no web pages, so the address is shown as text that can be copied.
const view = ref<"about" | "licenses">("about");
const version = ref("");
const credits = ref("");
const licenses = ref<LicenseSection[] | null>(null);
const dialog = ref<HTMLElement | null>(null);

const creditLines = computed(() => credits.value.split("\n").filter((line) => line !== ""));
/** One line for a section's summary: the first packages, the rest is behind the arrow. */
const namesOf = (section: LicenseSection): string => section.packages.map((p) => p.name).join(", ");

function close(): void {
  state.aboutOpen = false;
}

async function showLicenses(): Promise<void> {
  view.value = "licenses";
  licenses.value ??= await loadLicenses();
}

function onKey(event: KeyboardEvent): void {
  if (event.key !== "Escape") return;
  event.stopPropagation();
  if (view.value === "licenses") view.value = "about";
  else close();
}

// Opening starts at the About page and puts the focus into the dialog; the keys are read only while it is open.
watch(
  () => state.aboutOpen,
  async (open) => {
    if (!open) {
      window.removeEventListener("keydown", onKey, true);
      return;
    }
    view.value = "about";
    window.addEventListener("keydown", onKey, true);
    version.value = await getVersion().catch(() => "");
    await nextTick();
    dialog.value?.focus();
  },
);
// The credits follow the language of the app, also while the window is open.
watch(
  [() => state.aboutOpen, language],
  async ([open, code]) => {
    if (open) credits.value = await api.aboutCredits(code).catch(() => "");
  },
  { immediate: true },
);
onBeforeUnmount(() => window.removeEventListener("keydown", onKey, true));
</script>

<template>
  <div v-if="state.aboutOpen" class="scrim" @pointerdown.self="close()">
    <section ref="dialog" class="about" :class="{ wide: view === 'licenses' }" role="dialog" aria-modal="true" aria-labelledby="about-title" tabindex="-1">
      <template v-if="view === 'about'">
        <h2 id="about-title">{{ APP_NAME }}</h2>
        <p v-if="version" class="version">{{ t("Version %@", version) }}</p>
        <dl>
          <dt>{{ t("License") }}</dt>
          <dd>{{ LICENSE_ID }}</dd>
          <dt>{{ t("Source code") }}</dt>
          <dd class="text">{{ SOURCE_URL }}</dd>
        </dl>
        <h3>{{ t("Sky catalogs") }}</h3>
        <p v-for="line in creditLines" :key="line" class="credit text">{{ line }}</p>
        <div class="acts">
          <button type="button" class="btn" @click="showLicenses()">{{ t("Third-Party Licenses") }}</button>
          <button type="button" class="btn primary" @click="close()">{{ t("Close") }}</button>
        </div>
      </template>
      <template v-else>
        <h2 id="about-title">{{ t("Third-Party Licenses") }}</h2>
        <p class="lead">{{ t("The software that Siderea Stack contains, each under its own license.") }}</p>
        <div class="list">
          <details v-for="(section, index) in licenses ?? []" :key="index">
            <summary>
              <strong>{{ section.license }}</strong>
              <span class="names">{{ namesOf(section) }}</span>
            </summary>
            <ul>
              <li v-for="p in section.packages" :key="`${p.name} ${p.version}`">
                {{ p.name }} {{ p.version }}<span v-if="p.url" class="url"> {{ p.url }}</span>
              </li>
            </ul>
            <pre>{{ section.text }}</pre>
          </details>
        </div>
        <div class="acts">
          <button type="button" class="btn" @click="view = 'about'">{{ t("Back") }}</button>
          <button type="button" class="btn primary" @click="close()">{{ t("Close") }}</button>
        </div>
      </template>
    </section>
  </div>
</template>

<style scoped>
.scrim {
  position: fixed;
  inset: 0;
  z-index: 10;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--scrim);
}
.about {
  display: flex;
  flex-direction: column;
  gap: var(--s-8);
  width: min(520px, 92%);
  max-height: 86%;
  padding: var(--s-16);
  overflow: auto;
  background: var(--bg);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
  outline: none;
}
.about.wide {
  width: min(860px, 92%);
  height: min(640px, 86%);
}
h2 {
  margin: 0;
  font-size: var(--fs-l);
}
h3 {
  margin: var(--s-8) 0 0;
  font-size: var(--fs-s);
  font-weight: var(--fw-strong);
}
.version,
.lead {
  margin: 0;
  color: var(--muted);
}
dl {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--s-4) var(--s-12);
  margin: 0;
}
dt {
  color: var(--muted);
}
dd {
  margin: 0;
}
.text {
  user-select: text;
  overflow-wrap: anywhere;
}
.credit {
  margin: 0;
  font-size: var(--fs-s);
}
.acts {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
  margin-top: var(--s-8);
}
.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  background: var(--field);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  user-select: text;
}
details {
  border-bottom: var(--hairline) solid var(--line);
}
summary {
  display: flex;
  gap: var(--s-12);
  padding: var(--s-4) var(--s-8);
  font-size: var(--fs-s);
  cursor: default;
}
summary strong {
  flex: none;
  min-width: 120px;
}
.names {
  min-width: 0;
  overflow: hidden;
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}
ul {
  margin: 0;
  padding: var(--s-4) var(--s-8) 0 var(--s-24);
  font-size: var(--fs-s);
}
.url {
  color: var(--muted);
  overflow-wrap: anywhere;
}
pre {
  margin: var(--s-8);
  padding: var(--s-8);
  background: var(--bg);
  border: var(--hairline) solid var(--line);
  border-radius: var(--r);
  font: var(--fs-xs) / 1.45 var(--font-mono);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
