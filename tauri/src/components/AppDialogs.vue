<script setup lang="ts">
import { t } from "../i18n";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { isFileNameAllowed } from "../logic/settings";
import { questionKey, removalKey } from "../logic/unsaved";
import { TEXTS } from "../logic/texts";
import { chooseSnapshotFolder, confirmSnapshot, refreshSnapshotExists } from "../projectState";
import { answerQuestion, confirmRemoveDesktop, state } from "../state";

// The questions before edits are discarded (Return never chooses the button that discards; Escape cancels) and the dialogs of SIDEREA-250: Save Snapshot (name, location, open the copy right away, a warning when the file is there) and the message
// that GraXpert was not found, with where to get it. The link is shown and can be copied: the app opens no web pages (no shell access).
const T = TEXTS.snapshot;
const G = TEXTS.graxpert;
const nameOk = computed(() => (state.snapshotDialog ? isFileNameAllowed(state.snapshotDialog.name) : false));
const copied = ref(false);

const D = TEXTS.discard;
const R = TEXTS.desktopRemoval;
const question = computed(() => (state.question ? D[state.question.kind] : null));
const cancelButton = ref<HTMLButtonElement | null>(null);
const removalCancel = ref<HTMLButtonElement | null>(null);
const labelOf = (index: number): string => state.canvas.labels[index] || t("Desktop %lld", index + 1);

function onKey(event: KeyboardEvent): void {
  if (state.question) {
    // Capture phase: the keys of the question are not the keys of the commands behind it.
    if (questionKey(event.key) === "cancel") {
      event.preventDefault();
      event.stopPropagation();
      answerQuestion(false);
    }
    return;
  }
  const removal = state.desktopRemoval;
  if (removal) {
    const action = removalKey(event.key, removal.choice);
    if (action === null) return;
    event.preventDefault();
    event.stopPropagation();
    if (action === "cancel") state.desktopRemoval = null;
    else void confirmRemoveDesktop();
    return;
  }
  if (event.key !== "Escape") return;
  state.snapshotDialog = null;
  state.graxpertMissing = null;
}
onMounted(() => window.addEventListener("keydown", onKey, true));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey, true));

// Cancel takes the focus when a question opens, so a pressed Return lands on it even where the key handler is not reached.
watch(
  () => [state.question, state.desktopRemoval],
  async () => {
    await nextTick();
    (cancelButton.value ?? removalCancel.value)?.focus();
  },
);

async function copyLink(): Promise<void> {
  if (!state.graxpertMissing) return;
  await navigator.clipboard.writeText(state.graxpertMissing).catch(() => undefined);
  copied.value = true;
}
</script>

<template>
  <div v-if="state.question && question" class="scrim" @click.self="answerQuestion(false)">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="q-title" aria-describedby="q-body">
      <h2 id="q-title">{{ question.title }}</h2>
      <p id="q-body" class="hint">{{ question.message }}</p>
      <footer>
        <button ref="cancelButton" type="button" class="btn primary" @click="answerQuestion(false)">{{ D.cancel }}</button>
        <button type="button" class="btn danger" @click="answerQuestion(true)">{{ question.confirm }}</button>
      </footer>
    </div>
  </div>

  <div v-if="state.desktopRemoval" class="scrim" @click.self="state.desktopRemoval = null">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="r-title" aria-describedby="r-body">
      <h2 id="r-title">{{ R.title(labelOf(state.desktopRemoval.index)) }}</h2>
      <p id="r-body" class="hint">{{ R.question(state.desktopRemoval.count) }}</p>
      <fieldset class="choices" role="radiogroup" :aria-label="R.groupLabel">
        <label v-for="target in state.desktopRemoval.targets" :key="target" class="check">
          <input v-model="state.desktopRemoval.choice" type="radio" name="removal" :value="target" />{{ R.moveTo(labelOf(target)) }}
        </label>
        <label class="check"><input v-model="state.desktopRemoval.choice" type="radio" name="removal" :value="null" />{{ R.discard }}</label>
      </fieldset>
      <p v-if="state.desktopRemoval.choice === null && state.desktopRemoval.unsaved > 0" class="warning" role="alert">{{ R.unsaved(state.desktopRemoval.unsaved) }}</p>
      <footer>
        <!-- Discarding is not what Return does: while it is chosen, Cancel is the emphasized button. -->
        <button ref="removalCancel" type="button" class="btn" :class="{ primary: state.desktopRemoval.choice === null }" @click="state.desktopRemoval = null">{{ R.cancel }}</button>
        <button type="button" class="btn" :class="state.desktopRemoval.choice === null ? 'danger' : 'primary'" @click="confirmRemoveDesktop()">
          {{ state.desktopRemoval.choice === null ? R.discardAndRemove : R.moveAndRemove }}
        </button>
      </footer>
    </div>
  </div>

  <div v-if="state.snapshotDialog" class="scrim" @click.self="state.snapshotDialog = null">
    <form class="dialog" role="dialog" aria-modal="true" aria-labelledby="snapshot-title" @submit.prevent="confirmSnapshot()">
      <h2 id="snapshot-title">{{ T.title }}</h2>
      <label class="field">
        <span>{{ T.name }}</span>
        <span class="with-extension">
          <input v-model="state.snapshotDialog.name" class="text" type="text" autofocus spellcheck="false" :aria-invalid="!nameOk" @input="refreshSnapshotExists()" />
          <span class="mono extension">.{{ state.snapshotDialog.plan.fileExtension }}</span>
        </span>
      </label>
      <div class="field">
        <span id="snapshot-location">{{ T.location }}</span>
        <span class="with-extension">
          <span class="mono location" :title="state.snapshotDialog.directory">{{ state.snapshotDialog.directory }}</span>
          <button type="button" class="btn" aria-describedby="snapshot-location" @click="chooseSnapshotFolder()">{{ T.choose }}</button>
        </span>
      </div>
      <label class="check"><input v-model="state.snapshotDialog.openAfter" type="checkbox" />{{ T.openAfter }}</label>
      <p v-if="!nameOk" class="warning" role="alert">{{ T.badName }}</p>
      <p v-else-if="state.snapshotDialog.exists" class="warning" role="alert">{{ T.exists }}</p>
      <footer>
        <button type="button" class="btn" @click="state.snapshotDialog = null">{{ T.cancel }}</button>
        <button type="submit" class="btn primary" :disabled="!nameOk">{{ T.save }}</button>
      </footer>
    </form>
  </div>

  <div v-if="state.graxpertMissing" class="scrim" @click.self="state.graxpertMissing = null">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="gx-title" aria-describedby="gx-body">
      <h2 id="gx-title">{{ G.missingTitle }}</h2>
      <p id="gx-body" class="hint">{{ G.missingBody }}</p>
      <p class="mono link">{{ state.graxpertMissing }}</p>
      <footer>
        <button class="btn" @click="copyLink()">{{ copied ? "✓" : G.copyLink }}</button>
        <button class="btn primary" @click="state.graxpertMissing = null; copied = false">{{ G.close }}</button>
      </footer>
    </div>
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
.dialog {
  display: flex;
  flex-direction: column;
  gap: var(--s-12);
  width: var(--w-dialog);
  max-width: 90%;
  padding: var(--s-16);
  background: var(--panel);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r-l);
  box-shadow: var(--shadow);
}
h2 {
  margin: 0;
  font-size: var(--fs-l);
}
.hint {
  margin: 0;
  color: var(--muted);
}
.field {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
}
.with-extension {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.text {
  flex: 1;
  min-width: 0;
  height: var(--h-field);
  padding: 0 var(--s-8);
  background: var(--field);
  border: var(--hairline) solid var(--line-strong);
  border-radius: var(--r);
  user-select: text;
  -webkit-user-select: text;
}
.text[aria-invalid="true"] {
  border-color: var(--danger);
}
.extension,
.location {
  color: var(--muted);
}
.location {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.choices {
  display: flex;
  flex-direction: column;
  gap: var(--s-4);
  margin: 0;
  padding: 0;
  border: 0;
}
.btn.danger {
  border-color: var(--danger);
  color: var(--danger);
}
.check {
  display: flex;
  align-items: center;
  gap: var(--s-8);
}
.warning {
  margin: 0;
  color: var(--warning);
}
.link {
  margin: 0;
  user-select: text;
  -webkit-user-select: text;
  word-break: break-all;
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
