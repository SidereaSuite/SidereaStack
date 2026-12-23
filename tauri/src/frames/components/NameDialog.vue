<script setup lang="ts">
import { ref } from "vue";
import { t } from "../../i18n";
import FramesDialog from "./FramesDialog.vue";

// A name typed into a dialog (New Session, Rename Session). Return confirms, an empty name only where `canBeEmpty` says it means "the automatic one".
const props = defineProps<{ title: string; message?: string; initial: string; placeholder?: string; canBeEmpty?: boolean; confirm: string }>();
const emit = defineEmits<{ done: [name: string]; close: [] }>();
const name = ref(props.initial);
const valid = (): boolean => props.canBeEmpty === true || name.value.trim() !== "";
function submit(): void {
  if (valid()) emit("done", name.value.trim());
}
</script>

<template>
  <FramesDialog :title="title" @close="emit('close')">
    <form class="form" @submit.prevent="submit()">
      <p v-if="message" class="fr-muted msg">{{ message }}</p>
      <input v-model="name" data-initial class="fr-field" type="text" :placeholder="placeholder" :aria-label="t('Name')" />
      <footer>
        <button type="button" class="btn" @click="emit('close')">{{ t("Cancel") }}</button>
        <button type="submit" class="btn primary" :disabled="!valid()">{{ confirm }}</button>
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
.msg {
  margin: 0;
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--s-8);
}
</style>
