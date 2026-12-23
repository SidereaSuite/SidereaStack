import { createApp } from "vue";
import App from "./App.vue";
import SettingsView from "./components/SettingsView.vue";
import { startTheme } from "./theme";
import { startLanguage } from "./i18n";
import { openDroppedFiles } from "./openFromOutside";
import { detectPlatform, isMac } from "./logic/platform";
import "./styles/carbon-tokens.css";
import "./styles/icons.css";
import "./styles/layout.css";
import "./styles/base.css";

startLanguage();
document.documentElement.dataset.platform = isMac(detectPlatform(navigator.userAgent)) ? "macos" : "other";
// The settings window is the same page with another root (`settings_open` in Rust loads it with the hash #/settings).
if (location.hash === "#/settings") {
  startTheme();
  createApp(SettingsView).mount("#app");
} else {
  createApp(App).mount("#app");
  openDroppedFiles();
}
// The measurement of PERFORMANCE.md: only in development builds, and only when the app was started with SIDEREA_NEXT_BENCH.
if (import.meta.env.DEV) void import("./devBench").then((bench) => bench.runBenchIfRequested());
