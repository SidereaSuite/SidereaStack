<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import MenuBar from "./components/MenuBar.vue";
import { isMac } from "./logic/platform";
import { platform, startCommands, stopCommands } from "./commands";
import HistoryStrip from "./components/HistoryStrip.vue";
import Inspector from "./components/Inspector.vue";
import ToolPanel from "./components/ToolPanel.vue";
import MinimizedBar from "./components/MinimizedBar.vue";
import Surface from "./components/Surface.vue";
import StatusBar from "./components/StatusBar.vue";
import Toolbar from "./components/Toolbar.vue";
import CopyStepsDialog from "./components/CopyStepsDialog.vue";
import AboutDialog from "./components/AboutDialog.vue";
import HeaderDialog from "./components/HeaderDialog.vue";
import StartView from "./components/StartView.vue";
import AppDialogs from "./components/AppDialogs.vue";
import CalibrationDialog from "./frames/components/CalibrationDialog.vue";
import FramesQuestions from "./frames/components/FramesQuestions.vue";
import FramesStep from "./frames/components/FramesStep.vue";
import SessionManagerDialog from "./frames/components/SessionManagerDialog.vue";
import AnalyzeStep from "./analyze/components/AnalyzeStep.vue";
import ExportStep from "./export/components/ExportStep.vue";
import StackQuestions from "./stack/components/StackQuestions.vue";
import StackStep from "./stack/components/StackStep.vue";
import { saveSetting, startApp, startVisible } from "./projectState";
import { startTheme, storedTextSize } from "./theme";
import type { Appearance } from "./logic/theme";
import { frames } from "./frames/state";
import { refreshUsage, setTextSize, startSession, state } from "./state";

state.appearance = startTheme();
// The Text Size setting is applied before the first paint of the window, so nothing jumps.
setTextSize(storedTextSize());

// The settings are kept by Rust (SIDEREA-250): the choice goes there, and what comes back is applied to the window.
function choose(next: Appearance): void {
  void saveSetting({ appearance: next });
}

let usageTimer: number | undefined;
onMounted(() => {
  // CPU and memory in the status bar: read every two seconds, which is also the window the CPU share is averaged over.
  void refreshUsage();
  usageTimer = window.setInterval(() => void refreshUsage(), 2000);
  // Keys, the system menu of the Mac and the files the system opens (`commands.ts`) start once the session of Rust is followed, since a file
  // that waited for the window opens at once.
  void startSession()
    .then(() => startApp())
    .catch((error) => (state.error = String(error)))
    .finally(() => void startCommands());
});
onBeforeUnmount(() => {
  stopCommands();
  window.clearInterval(usageTimer);
});
</script>

<template>
  <div class="window">
    <!-- The Mac has the system's menu bar; Windows and Linux draw the same menu in the window. -->
    <MenuBar v-if="!isMac(platform)" />
    <Toolbar :appearance="state.appearance" :start="startVisible()" @appearance="choose" />
    <StartView v-if="startVisible()" />
    <!-- The Frames step of an open project is a page of its own (SIDEREA-257); without a project the step shows the tool panel as before. -->
    <FramesStep v-else-if="state.step === 'frames' && state.project" />
    <!-- The Analyze and Export steps are pages of their own too (SIDEREA-259). -->
    <AnalyzeStep v-else-if="state.step === 'analyze' && state.project" />
    <StackStep v-else-if="state.step === 'stack' && state.project" />
    <ExportStep v-else-if="state.step === 'export'" />
    <div v-else class="body">
      <aside class="side">
        <ToolPanel />
        <Inspector />
      </aside>
      <div class="main">
        <Surface class="area" />
        <MinimizedBar />
        <HistoryStrip v-if="state.historyShown" />
      </div>
    </div>
    <StatusBar :start="startVisible()" />
    <CopyStepsDialog />
    <HeaderDialog />
    <AboutDialog />
    <AppDialogs />
    <!-- The question before quitting with unsaved frame changes may come from any step. -->
    <FramesQuestions />
    <!-- Sessions and Calibration and Manage Sessions are commands of the File menu: they open over any step (SIDEREA-274). -->
    <CalibrationDialog v-if="frames.calibrationOpen && state.project" @close="frames.calibrationOpen = false" />
    <SessionManagerDialog v-if="frames.sessionsOpen && state.project" @close="frames.sessionsOpen = null" />
    <!-- The question before quitting while a stack or the queue runs, and the listener that opens finished stacks (SIDEREA-259). -->
    <StackQuestions />
  </div>
</template>

<style scoped>
.window {
  height: 100%;
  display: flex;
  flex-direction: column;
}
.body {
  flex: 1;
  min-height: 0;
  display: flex;
}
.side {
  width: var(--side);
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  border-right: var(--hairline) solid var(--line);
}
.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.area {
  flex: 1;
  min-height: 0;
}
</style>
